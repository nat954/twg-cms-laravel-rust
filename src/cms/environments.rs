//! Environments: copies of a site to test in, such as a staging. An
//! environment is a site of its own, with its own schema, domains, users, and
//! API keys, that remembers which site it copies: its master. The master's
//! content can be synced into an environment at any time, and an
//! environment's content pushed back to the master.
//!
//! Users, roles, and API keys are copied once, when an environment is made.
//! After that each side keeps its own, so someone can be given an account on
//! a staging without being able to touch the live site.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use laravel::db::{self, AssertSqlSafe};
use laravel::model::update;
use laravel::prelude::*;
use laravel::storage;
use laravel::stream::TryStreamExt;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::cms::access::AccessCache;
use crate::cms::settings::General;
use crate::cms::{content, sites};
use crate::models::{Setting, Site, User};

/// The setting that records when a site's content last changed.
pub const CHANGED_AT: &str = "content_changed_at";

/// Tables that belong to the install or to one running copy, never to content.
const NEVER_COPIED: &[&str] = &[
    "migrations",
    "sites",
    "sessions",
    "cache",
    "cache_locks",
    "jobs",
    "job_batches",
    "job_batch_jobs",
    "failed_jobs",
];

/// Who may sign in and what they may do. Copied only into a new environment.
const ACCOUNTS: &[&str] = &["users", "roles", "api_tokens"];

/// The slug of the site whose environments the current request deals with:
/// the current site, or its master when the current site is an environment.
pub fn master() -> String {
    sites::environment_of().unwrap_or_else(sites::current)
}

/// The environments of the current master.
pub async fn all() -> laravel::Result<Vec<Site>> {
    let master = master();

    Ok(sites::registry()
        .await?
        .into_iter()
        .filter(|site| site.environment_of.as_deref() == Some(master.as_str()))
        .collect())
}

pub async fn find(slug: &str) -> laravel::Result<Option<Site>> {
    Ok(all().await?.into_iter().find(|site| site.slug == slug))
}

/// What the admin shows about the master and each of its environments.
pub async fn overview() -> laravel::Result<Value> {
    let master = master();
    let master_schema = schema(&master).await?;
    let master_changed = changed_at(&master_schema).await?;

    let name = if master.is_empty() {
        sites::on_registry(General::read()).await?.site_name
    } else {
        sites::registry()
            .await?
            .into_iter()
            .find(|site| site.slug == master)
            .map(|site| site.name)
            .unwrap_or_default()
    };

    let mut environments = Vec::new();
    for environment in all().await? {
        let edited = changed_at(&sites::connection_name(&environment.slug)).await?;

        environments.push(json!({
            "slug": environment.slug,
            "name": environment.name,
            "domains": environment.domains,
            "frontend_url": environment.frontend_url,
            "active": environment.active,
            "synced_at": environment.synced_at,
            "behind": is_later(master_changed, environment.synced_at),
            "edited": is_later(edited, environment.synced_at),
            "push_request": environment.push_requested_at.map(|at| json!({
                "at": at,
                "by": environment.push_requested_by,
                "note": environment.push_note,
            })),
        }));
    }

    Ok(json!({
        "current": sites::current(),
        "master": { "slug": master, "name": name, "changed_at": master_changed },
        "environments": environments,
    }))
}

fn is_later(changed: Option<Timestamp>, synced: Option<Timestamp>) -> bool {
    match (changed, synced) {
        (Some(changed), Some(synced)) => changed > synced,
        _ => false,
    }
}

pub struct NewEnvironment {
    pub name: String,
    pub domains: Vec<String>,
    pub frontend_url: Option<String>,
}

/// Makes an environment of the current site: a copy of everything in it,
/// accounts included. Call from the master.
pub async fn create(new: NewEnvironment) -> laravel::Result<Site> {
    let master = sites::current();
    let short = new.name.ascii().slug().replace('-', "_");
    let slug = if master.is_empty() {
        short
    } else {
        format!("{master}_{short}")
    };

    let environment = sites::on_registry(sites::register(
        &slug,
        &new.name,
        &new.domains,
        new.frontend_url.clone(),
        Some(master),
    ))
    .await?;

    match Box::pin(replace(&environment, Direction::FromMaster, true)).await {
        Ok(()) => synced(environment).await,
        Err(error) => {
            sites::on_registry(sites::destroy(environment)).await?;

            Err(error)
        }
    }
}

/// Replaces an environment's content with its master's. The environment's
/// own edits are lost. Its users, roles, and API keys stay. Call from the master.
pub async fn sync(environment: Site) -> laravel::Result<Site> {
    Box::pin(replace(&environment, Direction::FromMaster, false)).await?;

    synced(environment).await
}

/// Whether the master's content changed after the environment last took it,
/// so that pushing the environment would undo those changes.
pub async fn is_behind(environment: &Site) -> laravel::Result<bool> {
    let master_schema = schema(environment.environment_of.as_deref().unwrap_or_default()).await?;

    Ok(is_later(changed_at(&master_schema).await?, environment.synced_at))
}

/// Replaces the master's content with the environment's. The master's users,
/// roles, and API keys stay. Call from the master.
pub async fn push(environment: Site) -> laravel::Result<Site> {
    Box::pin(replace(&environment, Direction::ToMaster, false)).await?;

    synced(environment).await
}

/// Records that the environment and its master now hold the same content.
async fn synced(mut environment: Site) -> laravel::Result<Site> {
    sites::on_registry(async {
        update!(environment {
            synced_at: laravel::now(),
            push_requested_at: None::<Timestamp>,
            push_requested_by: None::<String>,
            push_note: None::<String>,
        })
        .await?;

        Ok(environment)
    })
    .await
}

/// Asks whoever manages the master to push the current environment's edits.
pub async fn request_push(user: &User, note: Option<String>) -> laravel::Result<()> {
    let Some(mut environment) = find(&sites::current()).await? else {
        invalid!(environment => "Only an environment can ask to be pushed.");
    };

    sites::on_registry(async {
        update!(environment {
            push_requested_at: laravel::now(),
            push_requested_by: format!("{} ({})", user.name, user.email),
            push_note: note,
        })
        .await
    })
    .await?;

    Ok(())
}

pub async fn dismiss_push_request(mut environment: Site) -> laravel::Result<()> {
    sites::on_registry(async {
        update!(environment {
            push_requested_at: None::<Timestamp>,
            push_requested_by: None::<String>,
            push_note: None::<String>,
        })
        .await
    })
    .await?;

    Ok(())
}

/// Deletes an environment with its content, users, and the uploads only it
/// used. Call from the master.
pub async fn destroy(environment: Site) -> laravel::Result<()> {
    let master = environment.environment_of.clone().unwrap_or_default();
    let folder = sites::media_root(&environment.slug);

    sites::on_registry(sites::unregister(environment)).await?;

    let kept = family_files(&master).await?;
    let disk = storage::disk("public")?;
    let uploads: Vec<String> = disk.all_files(&folder).try_collect().await?;

    for upload in uploads.iter().filter(|upload| !kept.contains(*upload)) {
        disk.delete(upload).await?;
    }

    Ok(())
}

/// Whether another member of the current site's family still shows a file.
/// Copies share their uploads, so a file is deleted with its last record.
pub async fn file_used_elsewhere(path: &str) -> laravel::Result<bool> {
    let master = master();
    let ours = sites::current();

    for slug in family(&master).await? {
        if slug != ours && files(&schema(&slug).await?).await?.contains(path) {
            return Ok(true);
        }
    }

    Ok(false)
}

/// Records that the current site's content changed just now.
pub async fn mark_changed() -> laravel::Result<()> {
    Setting::write(CHANGED_AT, &laravel::now().timestamp()).await
}

enum Direction {
    FromMaster,
    ToMaster,
}

/// Copies content between an environment and its master, then deletes the
/// uploads that only the replaced content used. Everything runs on the
/// connection of the side being replaced.
async fn replace(environment: &Site, direction: Direction, with_accounts: bool) -> laravel::Result<()> {
    let master = environment.environment_of.clone().unwrap_or_default();
    let master_schema = schema(&master).await?;
    let environment_schema = sites::connection_name(&environment.slug);
    let inside = Arc::new(environment.clone());

    match direction {
        Direction::FromMaster => {
            sites::within(inside, async {
                db::migrate().await?;

                let replaced = files(&environment_schema).await?;
                Box::pin(copy(&master_schema, &environment_schema, with_accounts)).await?;
                refreshed("synced").await?;

                delete_unused(replaced, &master).await
            })
            .await?
        }
        Direction::ToMaster => {
            sites::within(inside, db::migrate()).await??;

            let replaced = files(&master_schema).await?;
            Box::pin(copy(&environment_schema, &master_schema, with_accounts)).await?;
            refreshed("pushed").await?;

            delete_unused(replaced, &master).await
        }
    }
}

/// Lets go of everything remembered about the current site's old content.
async fn refreshed(action: &'static str) -> laravel::Result<()> {
    let access = laravel::resolve::<AccessCache>().await?;
    access.forget_roles();
    access.forget_tokens();

    content::changed("environment", action, 0, None).await
}

/// The schema a family member's tables live in.
async fn schema(slug: &str) -> laravel::Result<String> {
    if slug.is_empty() {
        // The query picks its connection when it is built, so build it inside.
        let name = sites::on_registry(async { db::query!("SELECT current_schema()").scalar::<String>().await }).await?;

        return Ok(name.unwrap_or_else(|| "public".to_owned()));
    }

    Ok(sites::connection_name(slug))
}

async fn family(master: &str) -> laravel::Result<Vec<String>> {
    let mut family = vec![master.to_owned()];

    family.extend(
        sites::registry()
            .await?
            .into_iter()
            .filter(|site| site.environment_of.as_deref() == Some(master))
            .map(|site| site.slug),
    );

    Ok(family)
}

async fn changed_at(schema: &str) -> laravel::Result<Option<Timestamp>> {
    let changed = db::default_connection()?
        .query(AssertSqlSafe(format!(
            "SELECT value #>> '{{}}' FROM \"{schema}\".settings WHERE key = '{CHANGED_AT}'"
        )))
        .scalar::<Option<String>>()
        .await?
        .flatten();

    Ok(changed.and_then(|changed| changed.parse().ok()))
}

/// Every upload a schema's media library points at, resized copies included.
async fn files(schema: &str) -> laravel::Result<HashSet<String>> {
    let paths = db::default_connection()?
        .query(AssertSqlSafe(format!(
            "SELECT path FROM \"{schema}\".media \
             UNION SELECT size.value ->> 'path' FROM \"{schema}\".media, jsonb_each(sizes) AS size"
        )))
        .select_as::<Option<String>>()
        .await?;

    Ok(paths.into_iter().flatten().collect())
}

async fn family_files(master: &str) -> laravel::Result<HashSet<String>> {
    let mut used = HashSet::new();

    for slug in family(master).await? {
        used.extend(files(&schema(&slug).await?).await?);
    }

    Ok(used)
}

async fn delete_unused(candidates: HashSet<String>, master: &str) -> laravel::Result<()> {
    let used = family_files(master).await?;
    let disk = storage::disk("public")?;

    for path in candidates.difference(&used) {
        disk.delete(path).await?;
    }

    Ok(())
}

/// Replaces the rows of every content table in `to` with those in `from`,
/// in one transaction on the current connection. Both schemas hold the same
/// tables. Without accounts, references to users follow the email address to
/// the matching user in `to`, and are cleared when there is none.
async fn copy(from: &str, to: &str, with_accounts: bool) -> laravel::Result<()> {
    db::transaction(async |tx| {
        let tables: Vec<String> = tx
            .query(AssertSqlSafe(format!(
                "SELECT table_name::text FROM information_schema.tables \
                 WHERE table_schema = '{to}' AND table_type = 'BASE TABLE' ORDER BY table_name"
            )))
            .select_as::<String>()
            .await?
            .into_iter()
            .filter(|table| !NEVER_COPIED.contains(&table.as_str()))
            .filter(|table| with_accounts || !ACCOUNTS.contains(&table.as_str()))
            .collect();

        // (table, column) -> the table it references
        let mut references: HashMap<(String, String), String> = HashMap::new();
        for row in tx
            .query(AssertSqlSafe(format!(
                "SELECT child.relname::text AS child, attribute.attname::text AS key, parent.relname::text AS parent \
                 FROM pg_constraint \
                 JOIN pg_class child ON child.oid = conrelid \
                 JOIN pg_class parent ON parent.oid = confrelid \
                 JOIN pg_attribute attribute ON attribute.attrelid = conrelid AND attribute.attnum = conkey[1] \
                 WHERE contype = 'f' AND connamespace = '\"{to}\"'::regnamespace"
            )))
            .select()
            .await?
        {
            references.insert((row.try_get("child")?, row.try_get("key")?), row.try_get("parent")?);
        }

        let tables = parents_first(tables, &references);

        let all = tables
            .iter()
            .map(|table| format!("\"{to}\".\"{table}\""))
            .collect::<Vec<_>>()
            .join(", ");
        tx.query(AssertSqlSafe(format!("TRUNCATE {all}"))).statement().await?;

        for table in &tables {
            let columns: Vec<String> = tx
                .query(AssertSqlSafe(format!(
                    "SELECT column_name::text FROM information_schema.columns \
                     WHERE table_schema = '{to}' AND table_name = '{table}' ORDER BY ordinal_position"
                )))
                .select_as::<String>()
                .await?;

            let values: Vec<String> = columns
                .iter()
                .map(|column| {
                    let to_user = references
                        .get(&(table.clone(), column.clone()))
                        .is_some_and(|parent| parent == "users");

                    if to_user && !with_accounts {
                        format!(
                            "(SELECT theirs.id FROM \"{to}\".users theirs \
                             JOIN \"{from}\".users ours ON lower(ours.email) = lower(theirs.email) \
                             WHERE ours.id = source.\"{column}\")"
                        )
                    } else {
                        format!("source.\"{column}\"")
                    }
                })
                .collect();
            let columns: Vec<String> = columns.iter().map(|column| format!("\"{column}\"")).collect();

            tx.query(AssertSqlSafe(format!(
                "INSERT INTO \"{to}\".\"{table}\" ({}) SELECT {} FROM \"{from}\".\"{table}\" source",
                columns.join(", "),
                values.join(", "),
            )))
            .statement()
            .await?;

            if columns.iter().any(|column| column == "\"id\"") {
                tx.query(AssertSqlSafe(format!(
                    "SELECT setval(sequence, GREATEST((SELECT max(id) FROM \"{to}\".\"{table}\"), 1)) \
                     FROM (SELECT pg_get_serial_sequence('\"{to}\".\"{table}\"', 'id') AS sequence) found \
                     WHERE sequence IS NOT NULL"
                )))
                .select()
                .await?;
            }
        }

        Ok(())
    })
    .await
}

/// Orders tables so that each comes after the tables its rows point at.
fn parents_first(mut waiting: Vec<String>, references: &HashMap<(String, String), String>) -> Vec<String> {
    let mut ordered: Vec<String> = Vec::new();

    while !waiting.is_empty() {
        let ready = |table: &String| {
            references.iter().all(|((child, _), parent)| {
                child != table || parent == table || ordered.contains(parent) || !waiting.contains(parent)
            })
        };

        // A cycle between tables cannot be ordered, so its tables go in as they are.
        let next = waiting.iter().position(ready).unwrap_or(0);
        ordered.push(waiting.remove(next));
    }

    ordered
}

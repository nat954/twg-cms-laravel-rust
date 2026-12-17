//! The records a fresh site needs before anyone signs in.

use laravel::model::create;

use crate::cms::access::{AccessCache, DEFAULT_ROLES};
use crate::models::{PostType, Role};

/// Creates the default roles and the `page` and `post` types. Safe to run
/// again: records that already exist are left alone.
pub async fn defaults() -> laravel::Result<()> {
    for role in DEFAULT_ROLES {
        if Role::query().filter(Role::slug.eq(role.slug)).exists().await? {
            continue;
        }

        let capabilities: Vec<String> = role
            .capabilities
            .iter()
            .map(|capability| (*capability).to_owned())
            .collect();

        create!(Role {
            slug: role.slug,
            name: role.name,
            description: role.description,
            capabilities,
            is_system: true,
        })
        .await?;
    }

    if !PostType::query().filter(PostType::slug.eq("page")).exists().await? {
        create!(PostType {
            slug: "page",
            name: "Pages",
            singular_name: "Page",
            icon: "file",
            hierarchical: true,
            has_archive: false,
            is_system: true,
            supports: supports(&["title", "editor", "excerpt", "thumbnail", "template", "parent"]),
            menu_position: 10,
        })
        .await?;
    }

    if !PostType::query().filter(PostType::slug.eq("post")).exists().await? {
        create!(PostType {
            slug: "post",
            name: "Posts",
            singular_name: "Post",
            icon: "pencil",
            rewrite_slug: "blog",
            is_system: true,
            supports: supports(&["title", "editor", "excerpt", "thumbnail", "author"]),
            menu_position: 11,
        })
        .await?;
    }

    laravel::resolve::<AccessCache>().await?.forget_roles();

    Ok(())
}

fn supports(features: &[&str]) -> Vec<String> {
    features.iter().map(|feature| (*feature).to_owned()).collect()
}

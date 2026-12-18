//! The assistant's working loop: ask the model, run the tools it calls, hand
//! back what they returned, and repeat until it has nothing left to do.

use laravel::http::Method;
use laravel::http::sse::{Event, Sender};
use laravel::model::update;
use laravel::prelude::*;
use serde_json::{Value, json};

use super::providers;
use super::settings::AgentSettings;
use super::tools::{self, Effect, Outcome};
use crate::http::middleware::ManagementApi;
use crate::models::{AgentConversation, ToolCall, ToolResult, Turn, User};

/// Model round trips in one go, so a model stuck in a loop cannot run forever.
const MOST_STEPS: usize = 40;

const REFUSED: &str = "The person refused this. Do not try it again unless they ask.";
const INTERRUPTED: &str = "This was interrupted before it ran.";

pub struct Assistant<'a> {
    pub user: &'a User,
    pub api: &'a ManagementApi,
    pub events: &'a Sender,
}

impl Assistant<'_> {
    /// Takes what the person said, and the files they handed over with it, and works on it.
    pub async fn hear(
        &self,
        conversation: &mut AgentConversation,
        text: String,
        files: Vec<String>,
    ) -> laravel::Result<()> {
        // Saying something else instead of answering "may I delete this?" means no.
        self.settle(conversation, false).await?;

        if conversation.messages.is_empty() {
            conversation.title = title_from(&text);
        }
        conversation.messages.push(Turn::User { text, files });
        self.save(conversation, Vec::new()).await?;

        self.work(conversation).await
    }

    /// Carries on after the person allowed or refused the deletions it asked about.
    pub async fn resume(&self, conversation: &mut AgentConversation, allowed: bool) -> laravel::Result<()> {
        self.settle(conversation, allowed).await?;

        self.work(conversation).await
    }

    async fn work(&self, conversation: &mut AgentConversation) -> laravel::Result<()> {
        let settings = AgentSettings::read().await?;

        let ready = settings
            .connection(&settings.provider)
            .and_then(|connection| Ok((connection, settings.chat_model()?)));
        let (connection, model) = match ready {
            Ok(ready) => ready,
            Err(problem) => return self.tell("failed", json!({ "message": problem })).await,
        };

        let offered = tools::available_to(self.user).await?;
        let system = self.instructions(&settings).await?;

        for _ in 0..MOST_STEPS {
            let reply = match providers::chat(&connection, &model, &system, &conversation.messages, &offered).await {
                Ok(reply) => reply,
                Err(problem) => return self.tell("failed", json!({ "message": problem })).await,
            };

            conversation.messages.push(Turn::Assistant {
                text: reply.text.clone(),
                calls: reply.calls.clone(),
                provider: connection.provider.id.to_owned(),
                native: reply.native,
            });
            self.save(conversation, Vec::new()).await?;

            if !reply.text.is_empty() {
                self.tell("said", json!({ "text": reply.text })).await?;
            }
            if reply.calls.is_empty() {
                return self.tell("finished", json!({})).await;
            }

            if settings.confirm_deletions && reply.calls.iter().any(deletes) {
                self.save(conversation, reply.calls.clone()).await?;

                return self.tell("asked", json!({ "calls": reply.calls })).await;
            }

            self.run(conversation, &reply.calls, true).await?;
        }

        self.tell(
            "failed",
            json!({ "message": format!("Stopped after {MOST_STEPS} steps. Say \"continue\" to carry on.") }),
        )
        .await
    }

    /// Answers every tool call the last reply left open, so the conversation
    /// is whole before anything is added to it.
    async fn settle(&self, conversation: &mut AgentConversation, deletions_allowed: bool) -> laravel::Result<()> {
        let pending = conversation.pending.to_vec();

        if !pending.is_empty() {
            return self.run(conversation, &pending, deletions_allowed).await;
        }

        // A connection dropped between a reply and its tool calls leaves them unanswered.
        if let Some(Turn::Assistant { calls, .. }) = conversation.messages.last()
            && !calls.is_empty()
        {
            let results = calls
                .iter()
                .map(|call| answered(call, Outcome::failure(INTERRUPTED)))
                .collect();

            conversation.messages.push(Turn::Tool { results });
            self.save(conversation, Vec::new()).await?;
        }

        Ok(())
    }

    async fn run(
        &self,
        conversation: &mut AgentConversation,
        calls: &[ToolCall],
        deletions_allowed: bool,
    ) -> laravel::Result<()> {
        let mut results = Vec::new();

        for call in calls {
            self.tell("calling", json!({ "call": call })).await?;

            let outcome = match tools::find(&call.name) {
                Some(tool) if tool.effect == Effect::Deletes && !deletions_allowed => Outcome::failure(REFUSED),
                Some(tool) => tool.run(self.api, self.user, &call.input).await?,
                None => Outcome::failure(format!("There is no `{}` tool.", call.name)),
            };

            self.tell(
                "called",
                json!({ "call_id": call.id, "name": call.name, "failed": outcome.failed, "changed": changes(call) && !outcome.failed }),
            )
            .await?;
            results.push(answered(call, outcome));
        }

        conversation.messages.push(Turn::Tool { results });
        self.save(conversation, Vec::new()).await
    }

    async fn instructions(&self, settings: &AgentSettings) -> laravel::Result<String> {
        let (_, overview) = self.api.send(self.user, Method::GET, "/me", None).await?;
        let site = &overview["data"];

        let listed = |records: &Value, name: &str| {
            records
                .as_array()
                .into_iter()
                .flatten()
                .map(|record| {
                    format!(
                        "{} ({})",
                        record[name].as_str().unwrap_or_default(),
                        record["slug"].as_str().unwrap_or_default()
                    )
                })
                .collect::<Vec<_>>()
                .join(", ")
        };

        let mut instructions = format!(
            "You are the assistant built into the admin of \"{site_name}\", a website managed with TWG CMS, a headless CMS. \
             You are working for {user}, whose role is {role}. Through your tools you can do what they can do in the admin screens, with their permissions: \
             create and edit entries, post types, taxonomies and terms, custom field groups, menus, options pages, SEO settings and redirects, users, roles, and settings.\n\n\
             When they ask for something, do it with the tools rather than explaining how they could do it themselves. \
             Look things up before changing them: read a record before you update it, and call get_entry_blueprint before filling in an entry's custom fields. \
             Some update tools replace the whole record, and their descriptions say so. For those, send back every value that should stay. \
             New entries are drafts unless they ask you to publish. \
             When a tool fails, read the error, fix what it names, and try again; tell them when something is not possible. \
             Anything that deletes is shown to them to approve before it runs, so call the tool directly instead of asking first.\n\n\
             They can hand you files with a message: media, CSV and other text files, and zip archives, which arrive already unpacked. \
             Read a text file with read_file, a long one in parts, and work through every row when asked to import one. \
             Put images and other media into the library with add_files_to_media, then use the media IDs it returns wherever they are wanted. \
             You cannot see inside an image, so do not invent alt text from nothing; base it on the file name or what they tell you. \
             You cannot create API keys; point them to the API keys screen for those. \
             Requests may arrive as transcribed speech, so read past small mishearings and ask when a name is unclear.\n\n\
             Keep replies short and plain. Say what you did, naming what you created or changed, and skip IDs unless they help. Write plain text without Markdown, since the panel shows your words as they are.\n\n\
             The site today ({today}):\n\
             Post types: {post_types}\n\
             Taxonomies: {taxonomies}\n\
             Options pages: {options_pages}",
            site_name = site["general"]["site_name"].as_str().unwrap_or("this site"),
            user = self.user.name,
            role = self.user.role,
            today = laravel::now().date(),
            post_types = listed(&site["post_types"], "name"),
            taxonomies = listed(&site["taxonomies"], "name"),
            options_pages = listed(&site["options_pages"], "title"),
        );

        if !settings.instructions.trim().is_empty() {
            instructions.push_str("\n\nThe site's administrators add:\n");
            instructions.push_str(settings.instructions.trim());
        }

        Ok(instructions)
    }

    /// Saves the conversation as it stands, with `pending` as the calls awaiting approval.
    async fn save(&self, conversation: &mut AgentConversation, pending: Vec<ToolCall>) -> laravel::Result<()> {
        // `update!` writes only what differs from the model, so the new values are taken off it first...
        let title = std::mem::take(&mut conversation.title);
        let messages = std::mem::take(&mut conversation.messages);

        update!(conversation {
            title,
            messages,
            pending,
        })
        .await?;

        Ok(())
    }

    async fn tell(&self, event: &str, data: Value) -> laravel::Result<()> {
        self.events.send(Event::new(event, Json(data))).await
    }
}

fn deletes(call: &ToolCall) -> bool {
    tools::find(&call.name).is_some_and(|tool| tool.effect == Effect::Deletes)
}

fn changes(call: &ToolCall) -> bool {
    tools::find(&call.name).is_some_and(|tool| tool.effect != Effect::Reads)
}

fn answered(call: &ToolCall, outcome: Outcome) -> ToolResult {
    ToolResult {
        call_id: call.id.clone(),
        name: call.name.clone(),
        content: outcome.content,
        failed: outcome.failed,
    }
}

fn title_from(text: &str) -> String {
    let line = text.lines().next().unwrap_or_default().trim();

    if line.chars().count() <= 60 {
        return line.to_owned();
    }

    format!("{}…", line.chars().take(59).collect::<String>().trim_end())
}

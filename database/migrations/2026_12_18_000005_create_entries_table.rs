use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("entries", |table| {
            table.id();
            table.string("post_type");
            table.foreign_id("parent_id").nullable().references("entries").null_on_delete();
            table.foreign_id("author_id").nullable().references("users").null_on_delete();
            table.string("title").length(1024);
            table.string("slug");
            table.string("path").length(2048).unique();
            table.string("status").default("draft");
            table.long_text("content").nullable();
            table.text("excerpt").nullable();
            table.foreign_id("featured_media_id").nullable().references("media").null_on_delete();
            table.string("template").nullable();
            table.integer("menu_order").default(0);
            table.jsonb("fields").default("{}");
            table.jsonb("seo").default("{}");
            table.timestamp("published_at").nullable();
            table.timestamps();

            table.index(["post_type", "status", "published_at"]);
            table.index(["post_type", "slug"]);
            table.index(["parent_id"]);
        })
        .await
}

use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("revisions", |table| {
            table.id();
            table.foreign_id("entry_id").references("entries").cascade_on_delete();
            table.foreign_id("author_id").nullable().references("users").null_on_delete();
            table.string("title").length(1024);
            table.long_text("content").nullable();
            table.text("excerpt").nullable();
            table.jsonb("fields").default("{}");
            table.jsonb("seo").default("{}");
            table.timestamps();

            table.index(["entry_id", "id"]);
        })
        .await
}

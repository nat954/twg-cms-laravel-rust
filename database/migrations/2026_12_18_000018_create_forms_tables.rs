use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("forms", |table| {
            table.id();
            table.string("slug").unique();
            table.string("title");
            table.text("description").nullable();
            table.jsonb("fields").default("[]");
            table.jsonb("settings").default("{}");
            table.boolean("active").default(true);
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("form_entries", |table| {
            table.id();
            table.foreign_id("form_id").constrained().cascade_on_delete();
            table.jsonb("values").default("{}");
            table.string("status").default("active");
            table.boolean("read").default(false);
            table.boolean("starred").default(false);
            table.string("ip").nullable();
            table.text("user_agent").nullable();
            table.text("source_url").nullable();
            table.timestamps();

            table.index(["form_id", "status", "created_at"]);
        })
        .await
}

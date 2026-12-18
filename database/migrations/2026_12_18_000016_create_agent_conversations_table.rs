use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("agent_conversations", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("title");
            table.jsonb("messages").default("[]");
            table.jsonb("pending").default("[]");
            table.timestamps();

            table.index(["user_id", "updated_at"]);
        })
        .await
}

use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("agent_files", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.text("name");
            table.string("mime_type").nullable();
            table.big_integer("size").default(0);
            table.text("path");
            table.string("archive").nullable();
            table.timestamps();

            table.index(["user_id", "archive"]);
        })
        .await
}

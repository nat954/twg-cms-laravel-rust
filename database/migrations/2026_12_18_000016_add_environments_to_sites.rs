use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("sites", |table| {
            table.string("environment_of").nullable();
            table.timestamp("synced_at").nullable();
            table.timestamp("push_requested_at").nullable();
            table.string("push_requested_by").nullable();
            table.text("push_note").nullable();
        })
        .await
}

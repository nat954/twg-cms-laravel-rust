use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("entries", |table| {
            table.drop_column("content");
        })
        .await?;

    tx.schema()
        .alter("revisions", |table| {
            table.drop_column("content");
        })
        .await
}

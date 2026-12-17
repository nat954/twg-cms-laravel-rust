use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("entries", |table| {
            table.string("language").nullable();
            table.foreign_id("translation_group").nullable();

            table.index(["translation_group"]);
        })
        .await?;

    tx.schema()
        .alter("terms", |table| {
            table.string("language").nullable();
            table.foreign_id("translation_group").nullable();
        })
        .await?;

    tx.schema()
        .alter("menus", |table| {
            table.string("language").nullable();
        })
        .await
}

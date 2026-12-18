use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("taxonomies", |table| {
            table.string("permalink").nullable();
            table.boolean("has_pages").default(true);
        })
        .await?;

    tx.query(
        "UPDATE taxonomies SET permalink = '/' || trim(both '/' from rewrite_slug) || '/{term}' \
         WHERE trim(both '/' from coalesce(rewrite_slug, '')) <> ''",
    )
    .statement()
    .await?;

    tx.schema()
        .alter("taxonomies", |table| {
            table.drop_column("rewrite_slug");
        })
        .await
}

use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("redirects", |table| {
            table.id();
            table.string("source").length(2048).unique();
            table.string("destination").length(2048);
            table.integer("status_code").default(301);
            table.boolean("is_regex").default(false);
            table.boolean("active").default(true);
            table.big_integer("hits").default(0);
            table.timestamps();
        })
        .await
}

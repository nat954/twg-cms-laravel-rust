use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("sites", |table| {
            table.id();
            table.string("slug").unique();
            table.string("name");
            table.jsonb("domains").default("[]");
            table.string("frontend_url").nullable();
            table.boolean("active").default(true);
            table.timestamps();
        })
        .await
}

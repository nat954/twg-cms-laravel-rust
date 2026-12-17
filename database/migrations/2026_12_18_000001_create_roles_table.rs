use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("roles", |table| {
            table.id();
            table.string("slug").unique();
            table.string("name");
            table.text("description").nullable();
            table.jsonb("capabilities").default("[]");
            table.boolean("is_system").default(false);
            table.timestamps();
        })
        .await
}

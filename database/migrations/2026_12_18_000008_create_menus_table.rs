use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("menus", |table| {
            table.id();
            table.string("slug").unique();
            table.string("name");
            table.string("location").nullable().index();
            table.jsonb("items").default("[]");
            table.jsonb("fields").default("{}");
            table.timestamps();
        })
        .await
}

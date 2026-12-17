use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("users", |table| {
            table.id();
            table.string("name");
            table.string("email").unique();
            table.timestamp("email_verified_at").nullable();
            table.string("password");
            table.string("role").default("subscriber").index();
            table.string("status").default("active");
            table.jsonb("fields").default("{}");
            table.remember_token();
            table.timestamps();
        })
        .await
}

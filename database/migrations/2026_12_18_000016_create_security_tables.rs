use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("login_failures", |table| {
            table.id();
            table.string("ip").length(45);
            table.string("login").nullable();
            table.string("surface").length(20);
            table.timestamps();
            table.index(["ip", "created_at"]);
            table.index(["login", "created_at"]);
        })
        .await?;

    tx.schema()
        .create("lockouts", |table| {
            table.id();
            table.string("ip").length(45).nullable();
            table.string("login").nullable();
            table.string("reason");
            table.integer("failures").default(0);
            table.timestamp("expires_at").nullable();
            table.timestamp("released_at").nullable();
            table.string("released_by").nullable();
            table.timestamps();
            table.index("ip");
            table.index("login");
        })
        .await
}

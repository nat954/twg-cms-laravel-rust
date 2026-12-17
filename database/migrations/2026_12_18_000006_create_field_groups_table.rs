use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("field_groups", |table| {
            table.id();
            table.string("key").unique();
            table.string("title");
            table.text("description").nullable();
            table.jsonb("fields").default("[]");
            table.jsonb("location").default("[]");
            table.integer("menu_order").default(0);
            table.string("position").default("normal");
            table.boolean("active").default(true);
            table.boolean("show_in_api").default(true);
            table.timestamps();
        })
        .await
}

use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("options_pages", |table| {
            table.id();
            table.string("slug").unique();
            table.string("title");
            table.string("menu_title").nullable();
            table.string("parent_slug").nullable();
            table.string("icon").nullable();
            table.string("capability").default("options.manage");
            table.integer("menu_position").default(80);
            table.boolean("show_in_api").default(true);
            table.jsonb("fields").default("{}");
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("settings", |table| {
            table.id();
            table.string("key").unique();
            table.jsonb("value").default("{}");
            table.timestamps();
        })
        .await
}

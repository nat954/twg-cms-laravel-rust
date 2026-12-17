use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("post_types", |table| {
            table.id();
            table.string("slug").unique();
            table.string("name");
            table.string("singular_name");
            table.text("description").nullable();
            table.string("icon").nullable();
            table.string("rewrite_slug").nullable();
            table.boolean("hierarchical").default(false);
            table.boolean("has_archive").default(true);
            table.boolean("is_public").default(true);
            table.boolean("is_system").default(false);
            table.jsonb("supports").default("[]");
            table.integer("menu_position").default(20);
            table.timestamps();
        })
        .await
}

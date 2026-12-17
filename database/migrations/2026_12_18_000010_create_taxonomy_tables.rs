use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("taxonomies", |table| {
            table.id();
            table.string("slug").unique();
            table.string("name");
            table.string("singular_name");
            table.text("description").nullable();
            table.string("rewrite_slug").nullable();
            table.boolean("hierarchical").default(false);
            table.boolean("is_public").default(true);
            table.boolean("is_system").default(false);
            table.jsonb("post_types").default("[]");
            table.integer("menu_position").default(0);
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("terms", |table| {
            table.id();
            table.string("taxonomy");
            table.foreign_id("parent_id").nullable().references("terms").null_on_delete();
            table.string("name");
            table.string("slug");
            table.text("description").nullable();
            table.jsonb("fields").default("{}");
            table.timestamps();

            table.unique(["taxonomy", "slug"]);
        })
        .await?;

    tx.schema()
        .create("entry_terms", |table| {
            table.id();
            table.foreign_id("entry_id").references("entries").cascade_on_delete();
            table.foreign_id("term_id").references("terms").cascade_on_delete();

            table.unique(["entry_id", "term_id"]);
            table.index(["term_id"]);
        })
        .await
}

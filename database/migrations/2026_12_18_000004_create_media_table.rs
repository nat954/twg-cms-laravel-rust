use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("media", |table| {
            table.id();
            table.string("disk").default("public");
            table.string("path").length(1024);
            table.string("filename");
            table.string("mime_type").nullable();
            table.big_integer("size").default(0);
            table.integer("width").nullable();
            table.integer("height").nullable();
            table.string("alt").length(1024).nullable();
            table.string("title").nullable();
            table.text("caption").nullable();
            table.foreign_id("uploaded_by").nullable().references("users").null_on_delete();
            table.timestamps();
        })
        .await
}

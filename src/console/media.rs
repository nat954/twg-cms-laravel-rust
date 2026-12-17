use laravel::console::{Console, command};
use laravel::model::update;
use laravel::storage;

use crate::cms::images;
use crate::models::Media;

/// Rebuild the resized copies of every image in the media library.
#[command("media:regenerate")]
pub async fn regenerate(console: &mut Console) -> laravel::Result<()> {
    let mut rebuilt = 0;

    for mut media in Media::query().order_by(Media::id).get().await? {
        let Some(mime_type) = media.mime_type.clone().filter(|mime_type| images::resizable(mime_type)) else {
            continue;
        };

        let original = storage::disk(&media.disk)?.get(&media.path).await?;

        images::remove(&media.disk, &media.sizes).await?;
        let sizes = images::generate(&media.disk, &media.path, &mime_type, original.to_vec()).await?;
        update!(media { sizes }).await?;

        rebuilt += 1;
    }

    console.info(format!("Rebuilt the sizes of {rebuilt} images."));

    Ok(())
}

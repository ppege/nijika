use crate::{Context, Error};
use std::sync::Arc;
use tokio::{task, time};

/// Renders a LaTeX expression
#[poise::command(
    slash_command,
    install_context = "Guild|User",
    interaction_context = "Guild|BotDm|PrivateChannel"
)]
pub async fn render(
    ctx: Context<'_>,
    #[description = "LaTeX expression"] expression: String,
    #[description = "Fill color"] color: Option<String>,
) -> Result<(), Error> {
    ctx.defer().await?;
    let userdata = ctx.data();
    let color: &str = match color {
        Some(ref c) => c,
        _ => "#FFAAAA",
    };

    let cloned_renderer = Arc::clone(&userdata.renderer);
    let now = time::Instant::now();
    let mut render = task::spawn_blocking(move || cloned_renderer.render(expression)).await??;
    render.set_color(color);
    let tempfile = Arc::new(
        async_tempfile::TempFile::builder()
            .suffix(".png")
            .create()
            .await?,
    );

    let tempfile_clone = Arc::clone(&tempfile);
    task::spawn_blocking(move || {
        let image = render.into_image(20.0)?;
        image.save(tempfile_clone.file_path())
    })
    .await??;
    let render_time_message = format!("-# Rendered in {:?}", now.elapsed());

    let reply = poise::CreateReply::default()
        .content(render_time_message)
        .attachment(serenity::all::CreateAttachment::path(tempfile.file_path()).await?);
    ctx.send(reply).await?;
    Ok(())
}

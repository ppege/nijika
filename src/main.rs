use poise::serenity_prelude as serenity;
use serenity::all::CreateAttachment;
use std::sync::Arc;
use tokio::{task, time};

struct Data {
    renderer: Arc<mathjax::MathJax>,
}

type Error = Box<dyn std::error::Error + Send + Sync>;
type Context<'a> = poise::Context<'a, Data, Error>;

/// Renders a LaTeX expression
#[poise::command(
    slash_command,
    install_context = "Guild|User",
    interaction_context = "Guild|BotDm|PrivateChannel"
)]
async fn render(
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
        .attachment(CreateAttachment::path(tempfile.file_path()).await?);
    ctx.send(reply).await?;
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Error> {
    let token = std::env::var("DISCORD_TOKEN").expect("missing DISCORD_TOKEN");
    let intents =
        serenity::GatewayIntents::non_privileged() | serenity::GatewayIntents::MESSAGE_CONTENT;
    let framework_options = poise::FrameworkOptions {
        commands: vec![render()],
        ..Default::default()
    };
    let framework = poise::Framework::builder()
        .options(framework_options)
        .setup(|ctx, _, fw| {
            Box::pin(async move {
                let renderer = Arc::new(mathjax::MathJax::new()?);
                poise::builtins::register_globally(ctx, &fw.options().commands).await?;
                Ok(Data { renderer })
            })
        })
        .build();

    let client = serenity::ClientBuilder::new(token, intents)
        .framework(framework)
        .await;
    client?.start().await?;
    Ok(())
}

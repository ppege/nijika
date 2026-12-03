use poise::serenity_prelude as serenity;
use std::sync::Arc;

mod commands;

pub(crate) struct Data {
    user_agent: Arc<str>,
    renderer: Arc<mathjax::MathJax>,
    reqwest_client: reqwest::Client,
}

pub(crate) type Error = Box<dyn std::error::Error + Send + Sync>;
pub(crate) type Context<'a> = poise::Context<'a, Data, Error>;

#[tokio::main]
async fn main() -> Result<(), Error> {
    let token = std::env::var("DISCORD_TOKEN").expect("missing DISCORD_TOKEN");
    let intents =
        serenity::GatewayIntents::non_privileged() | serenity::GatewayIntents::MESSAGE_CONTENT;
    let framework_options = poise::FrameworkOptions {
        commands: vec![commands::render(), commands::wiki()],
        ..Default::default()
    };
    let framework = poise::Framework::builder()
        .options(framework_options)
        .setup(|ctx, _, fw| {
            Box::pin(async move {
                let user_agent: Arc<str> = include_str!("user-agent.txt").trim().into();
                let renderer = Arc::new(mathjax::MathJax::new()?);
                let reqwest_client = reqwest::Client::new();
                poise::builtins::register_globally(ctx, &fw.options().commands).await?;
                Ok(Data {
                    user_agent,
                    renderer,
                    reqwest_client,
                })
            })
        })
        .build();

    let mut client = serenity::ClientBuilder::new(token, intents)
        .framework(framework)
        .await?;

    if let Err(e) = client.start().await {
        eprintln!("Client error: {e:?}");
    }

    Ok(())
}

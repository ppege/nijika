use crate::Context;
use crate::Error;
use serenity::builder::CreateActionRow;
use serenity::builder::CreateSelectMenu;
use serenity::builder::CreateSelectMenuOption;
use serenity::collector::ComponentInteractionCollector;
use serenity::model::application::ComponentInteractionDataKind;
use std::collections;

macro_rules! send_url {
    ($ctx:expr, $format:expr, $query:expr $(,)?) => {{
        let encoded_query = urlencoding::encode($query);
        $ctx.say(format!($format, encoded_query))
    }};
}

macro_rules! fetch_and_extract {
    ($json_body:expr, $client:expr, $user_agent:expr, $format:expr, $query:expr, $extractor:expr $(,)?) => {{
        let url = format!($format, $query);
        let response = $client
            .get(url)
            .header("User-Agent", $user_agent)
            .send()
            .await?;
        let body = response.bytes().await?;
        *$json_body = serde_json::from_slice(&body)?;
        let extracted = ($extractor)($json_body).ok_or("Invalid api response")?;
        Ok(extracted)
    }};
}

async fn send_disambiguation_menu(
    ctx: Context<'_>,
    options: impl Into<Vec<CreateSelectMenuOption>>,
) -> Result<poise::ReplyHandle<'_>, Error> {
    let reply = ctx
        .reply_builder(Default::default())
        .ephemeral(true)
        .components(vec![CreateActionRow::SelectMenu(CreateSelectMenu::new(
            "disambiguation",
            serenity::builder::CreateSelectMenuKind::String {
                options: options.into(),
            },
        ))]);

    let handle = ctx.send(reply).await?;
    Ok(handle)
}

async fn handle_disambiguation_interaction(
    ctx: Context<'_>,
    reply_handle: poise::ReplyHandle<'_>,
) -> Result<(), Error> {
    let interaction = ComponentInteractionCollector::new(ctx.serenity_context())
        .author_id(ctx.author().id)
        .channel_id(ctx.channel_id())
        .timeout(std::time::Duration::from_secs(60))
        .filter(|i| i.data.custom_id == "disambiguation")
        .await;

    if let Some(interaction) = interaction
        && let ComponentInteractionDataKind::StringSelect { values: value } = interaction.data.kind
    {
        let selected_query = value.first().expect("expected one selection");
        send_url!(
            ctx,
            "https://en.wikipedia.org/w/index.php?search={}",
            selected_query
        )
        .await?;
    }
    reply_handle.delete(ctx).await?;
    Ok(())
}

async fn fetch_page_categories<'a>(
    json_body: &'a mut serde_json::Value,
    client: &reqwest::Client,
    user_agent: &str,
    query: &str,
) -> Result<collections::HashSet<&'a str>, Error> {
    fetch_and_extract!(
        json_body,
        client,
        user_agent,
        "https://en.wikipedia.org/w/api.php?format=json&action=query&prop=categories&titles={}",
        query,
        |json_body: &'a serde_json::Value| -> Option<collections::HashSet<&'a str>> {
            let query = json_body.get("query")?;
            let pages = query.get("pages")?.as_object()?;
            let (_, page) = pages.iter().next()?;
            let cats = page.get("categories")?.as_array()?;
            cats.iter().map(|x| x.get("title")?.as_str()).collect()
        }
    )
}

async fn is_disambiguation_page(
    reqwest_client: &reqwest::Client,
    user_agent: &str,
    query: &str,
) -> Result<bool, Error> {
    let mut json_body = serde_json::Value::default();
    let page_categories =
        fetch_page_categories(&mut json_body, reqwest_client, user_agent, query).await?;
    Ok(page_categories.contains("Category:Disambiguation pages"))
}

async fn fetch_disambiguation_links<'a>(
    json_body: &'a mut serde_json::Value,
    client: &reqwest::Client,
    user_agent: &str,
    query: &str,
) -> Result<Vec<&'a str>, Error> {
    fetch_and_extract!(
        json_body,
        client,
        user_agent,
        "https://en.wikipedia.org/w/api.php?action=query&format=json&titles={}&prop=links&plnamespace=0&pllimit=max",
        query,
        |json_body: &'a serde_json::Value| -> Option<Vec<&'a str>> {
            let query = json_body.get("query")?;
            let pages = query.get("pages")?.as_object()?;
            let (_, page) = pages.iter().next()?;
            let links = page.get("links")?.as_array()?;
            links.iter().map(|x| x.get("title")?.as_str()).collect()
        },
    )
}

async fn disambiguate(ctx: Context<'_>, query: &str) -> Result<(), Error> {
    let userdata = ctx.data();
    let mut json_body = serde_json::Value::default();
    let links = fetch_disambiguation_links(
        &mut json_body,
        &userdata.reqwest_client,
        &userdata.user_agent,
        query,
    )
    .await?;

    let options = links
        .iter()
        .map(|x| CreateSelectMenuOption::new(*x, *x))
        .take(25)
        .collect::<Vec<_>>();

    let reply_handle = send_disambiguation_menu(ctx, options).await?;
    handle_disambiguation_interaction(ctx, reply_handle).await?;

    Ok(())
}

/// Search Wikipedia
#[poise::command(
    slash_command,
    install_context = "Guild|User",
    interaction_context = "Guild|BotDm|PrivateChannel"
)]
pub async fn wiki(
    ctx: Context<'_>,
    #[description = "Search query"] query: String,
) -> Result<(), Error> {
    let userdata = ctx.data();
    let user_agent: &str = &userdata.user_agent;

    if is_disambiguation_page(&userdata.reqwest_client, user_agent, &query).await? {
        disambiguate(ctx, &query).await?;
    } else {
        send_url!(
            ctx,
            "https://en.wikipedia.org/w/index.php?search={}",
            &query
        )
        .await?;
    }

    Ok(())
}

use std::{clone, sync::{Arc, Mutex}};
use serde::{Serialize, Deserialize};
use serenity::{Client, all::{Content, Context, EventHandler, GatewayIntents, Interaction, Reaction, ReactionType, UserId}, async_trait, client};
use sqlx::{Connection, Decode, Executor, MySqlConnection, prelude::FromRow};
#[derive(Serialize, Deserialize, Debug, Clone)]

struct Config {
    token: String,
    w_emoji: u64,
    l_emoji: u64,
    database_url: String
}

struct Bot {
    config: Config,
    database: sqlx::MySqlPool
}

#[derive(FromRow, Decode)]
struct Package {
    id: u64,
    display_name: String,
    avatar_url: String,
    w_count: u64,
    l_count: u64,
} 

impl Package {
    fn blank(id: u64) -> Package {
        Package{
            id,
            display_name: String::new(),
            avatar_url: String::new(),
            w_count: 0,
            l_count: 0
        }
    }
}

#[async_trait]
impl EventHandler for Bot {
    async fn reaction_add(&self, cxt: Context, interaction: Reaction) {
        let emoji = &interaction.emoji;
        match emoji {
            ReactionType::Custom {animated, id, name} => {
                let emoji_id = id.get();
                let delta = if emoji_id == self.config.w_emoji {
                    (1,0)
                } else if emoji_id == self.config.l_emoji {
                    (0,1)
                } else {
                    return;
                };
                let mut alter = get_or_create_package(&self.database, interaction.message_author_id.unwrap().get()).await;
                let user = cxt.http.get_user(UserId::new(alter.id)).await;
                if user.is_ok() {
                    let user = user.unwrap();
                    alter.display_name = user.display_name().to_string();
                    alter.avatar_url = user.avatar_url().unwrap_or(user.default_avatar_url());
                }
                alter.w_count += delta.0;
                alter.l_count += delta.1;
                update_package(&self.database, &alter).await;
            }
            _ => {}
        }
    }

    async fn reaction_remove(&self, cxt: Context, interaction: Reaction) {
        let emoji = &interaction.emoji;
        match emoji {
            ReactionType::Custom {animated, id, name} => {
                let emoji_id = id.get();
                let delta = if emoji_id == self.config.w_emoji {
                    (1,0)
                } else if emoji_id == self.config.l_emoji {
                    (0,1)
                } else {
                    return;
                };
                let msg = cxt.http.get_message(interaction.channel_id, interaction.message_id).await.unwrap();
                let mut alter = get_or_create_package(&self.database, msg.author.id.get()).await;
                let user = cxt.http.get_user(UserId::new(alter.id)).await;
                if user.is_ok() {
                    let user = user.unwrap();
                    alter.display_name = user.display_name().to_string();
                    alter.avatar_url = user.avatar_url().unwrap_or(user.default_avatar_url());
                }
                alter.w_count -= delta.0;
                alter.l_count -= delta.1;
                update_package(&self.database, &alter).await;
            }
            _ => {}
        }
    }
}
    

#[tokio::main]
async fn main() {
    let config = load_config("config.json");
    let con = sqlx::MySqlPool::connect(&config.database_url).await.unwrap();
    let bot = Bot{
        config: config.clone(),
        database: con
    };
    let mut client = Client::builder(config.token, GatewayIntents::GUILD_MESSAGE_REACTIONS).event_handler(bot).await.unwrap();
    client.start().await.unwrap();
}

fn load_config(path: &str) -> Config {
    let string = std::fs::read_to_string(path).unwrap();
    return serde_json::from_str(&string).unwrap();
} 

async fn get_or_create_package(con: &sqlx::MySqlPool, user: u64) -> Package {
    let existing = sqlx::query_as("SELECT * FROM ws WHERE id = ?;")
        .bind(user)
        .fetch_optional(con).await.unwrap();
    if existing.is_some() {
        return existing.unwrap();
    } else {
        return Package::blank(user);
    }
}

async fn update_package(con: &sqlx::MySqlPool, package: &Package) {
    sqlx::query("INSERT INTO ws (id, display_name, avatar_url, w_count, l_count) VALUES(?, ?, ?, ?, ?) AS new ON DUPLICATE KEY UPDATE display_name = new.display_name, avatar_url = new.avatar_url, w_count = new.w_count, l_count = new.l_count;")
        .bind(package.id)
        .bind(&package.display_name)
        .bind(&package.avatar_url)
        .bind(package.w_count)
        .bind(package.l_count)
        .execute(con).await.unwrap();
}
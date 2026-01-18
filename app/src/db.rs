use mongodb::{Client, Database, Collection};
use crate::models::{Vault, Transaction};
use crate::config::Config;

#[derive(Clone)]
pub struct Db {
    pub vaults: Collection<Vault>,
    pub transactions: Collection<Transaction>,
}

impl Db {
    pub async fn new(config: &Config) -> Result<Self, mongodb::error::Error> {
        let client = Client::with_uri_str(&config.mongodb_uri).await?;
        let db = client.database(&config.mongodb_db_name);
        
        Ok(Self {
            vaults: db.collection("vaults"),
            transactions: db.collection("transactions"),
        })
    }

}

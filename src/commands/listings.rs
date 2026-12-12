#[derive(clap::Args, Debug, Clone)]
#[command(args_override_self = true)]
pub struct Args {
    #[arg(long = "char", allow_negative_numbers = true)]
    pub char: Option<String>,
    #[arg(long = "item", allow_negative_numbers = true)]
    pub item: Option<String>,
    /// Show only listings with a unit buyout above the market floor
    #[arg(long)]
    pub undercut: bool,
    #[command(flatten)]
    pub output: crate::cli::OutputArgs,
}
use crate::{
    Context, Copper, Result,
    catalogue::{ItemRef, disclose_item_source, item_for},
    commands::CommandOutput,
    document::Document,
    http::Payload,
    journal::{row_payloads, source_documents},
    market::PriceTable,
    provenance::{Field, Source, SourceData, is_stale, sources},
};
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize, Default)]
pub struct RecordedPrice {
    pub buyout_copper: Option<Copper>,
    pub bid_copper: Option<Copper>,
    pub has_bid: Option<bool>,
    pub deposit_copper: Option<Copper>,
    pub expires_at: Option<String>,
}
#[derive(Clone, Debug, Deserialize)]
pub struct Pricing {
    #[serde(default)]
    pub available: Field<bool>,
    pub source: Option<SourceData>,
    pub recorded: Option<RecordedPrice>,
}
#[derive(Clone, Debug, Deserialize)]
pub struct Scan {
    pub available: Option<bool>,
    pub pricing: Option<Pricing>,
}
#[derive(Clone, Debug, Deserialize)]
pub struct ListingRecord {
    #[serde(rename = "floor_copper")]
    _floor_copper: Option<Copper>,
    #[serde(rename = "undercut")]
    _undercut: Option<bool>,
    pub item_id: Option<i64>,
    pub name: Option<String>,
    pub character: Option<String>,
    pub count: Option<i64>,
    pub price: Option<Pricing>,
}
#[derive(Clone, Debug, Deserialize)]
pub struct Listing {
    pub item_id: Option<i64>,
    pub name: Option<String>,
    pub character: Option<String>,
    pub count: Option<i64>,
    pub buyout_copper: Option<Copper>,
    pub expires_at: Option<String>,
    #[serde(default)]
    pub available: Field<bool>,
    pub floor_copper: Option<Copper>,
    pub undercut: Option<bool>,
}
impl Listing {
    pub fn item(&self) -> ItemRef<'_> {
        ItemRef {
            id: self.item_id,
            name: self.name.as_deref(),
            id_basis: None,
        }
    }
}
pub type ListingRow = Payload<Listing>;
#[derive(Clone, Debug, Deserialize)]
pub struct ListingData {
    #[serde(default)]
    pub listings: Vec<ListingRecord>,
    #[serde(default)]
    pub scans: Vec<Scan>,
    #[serde(default)]
    pub available: Field<bool>,
}
pub type Listings = Payload<ListingData>;

fn pricing_sources(data: &Listings, key: &str, pricing_key: &str) -> Result<Vec<Source>> {
    let documents = data
        .document()
        .get(key)
        .and_then(Document::as_array)
        .unwrap_or(&[]);
    documents
        .iter()
        .filter_map(|r| {
            r.get(pricing_key)
                .and_then(|p| p.get("source"))
                .filter(|s| s.truthy())
        })
        .map(|s| Payload::decode(s.clone(), "listing pricing source"))
        .collect()
}
pub fn listing_sources(data: &Listings) -> Result<Vec<Source>> {
    let scans = pricing_sources(data, "scans", "pricing")?;
    if !scans.is_empty() {
        return Ok(scans);
    }
    let rows = pricing_sources(data, "listings", "price")?;
    if !rows.is_empty() {
        return Ok(rows);
    }
    sources(data.document())
}
pub fn listing_rows(data: &Listings) -> Result<Vec<ListingRow>> {
    row_payloads(data.document(), "listings", "listing")
}
pub fn listings(
    character: Option<&str>,
    item: Option<&str>,
    prices: Option<&PriceTable>,
    context: &Context<'_>,
) -> Result<Listings> {
    let mut data: Listings = crate::roster::roster(
        context.http,
        context.config,
        "/listings",
        &[
            ("char".into(), Document::from(character)),
            ("item".into(), Document::from(item)),
        ],
    )?;
    let mut used = sources(data.document())?;
    used.extend(pricing_sources(&data, "scans", "pricing")?);
    let mut unique: Vec<Source> = vec![];
    for source in used {
        if !unique.iter().any(|s| s.document() == source.document()) {
            unique.push(source);
        }
    }
    data.set("sources", source_documents(unique))?;
    let Some(Document::Array(rows)) = data.document().get("listings") else {
        return Ok(data);
    };
    let mut enriched = Vec::with_capacity(rows.len());
    for (original, listing) in rows.iter().zip(&data.view().listings) {
        let mut row = original.clone();
        let floor = listing
            .item_id
            .and_then(|id| prices.and_then(|p| p.get(&id)))
            .and_then(|p| p.floor_copper);
        let recorded = original.get("price").and_then(|p| p.get("recorded"));
        for key in [
            "buyout_copper",
            "bid_copper",
            "has_bid",
            "deposit_copper",
            "expires_at",
        ] {
            row.set(
                key,
                recorded
                    .and_then(|r| r.get(key))
                    .cloned()
                    .unwrap_or(Document::Null),
            )?;
        }
        let price = listing.price.as_ref();
        let available = price.map(|p| &p.available);
        let available = match available {
            None | Some(Field::Missing) => Document::from(false),
            Some(Field::Null) => Document::Null,
            Some(Field::Value(v)) => Document::from(*v),
        };
        row.set("available", available)?;
        let recorded = price.and_then(|p| p.recorded.as_ref());
        let undercut = match (
            price.and_then(|p| p.available.as_ref()),
            floor,
            recorded.and_then(|p| p.buyout_copper),
            listing.count,
        ) {
            (Some(true), Some(floor), Some(buyout), Some(count)) if count != 0 => {
                Some(buyout.0 as f64 / count as f64 > floor.0 as f64)
            }
            _ => None,
        };
        row.set("floor_copper", Document::from_typed(&floor)?)?;
        row.set("undercut", Document::from(undercut))?;
        enriched.push(row);
    }
    data.set("listings", Document::Array(enriched))?;
    Ok(data)
}
pub fn run(args: &Args, context: &Context<'_>) -> Result<CommandOutput> {
    let item = args
        .item
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(|s| item_for(s, context))
        .transpose()?;
    let (prices, market_source) = crate::market::market_table(context)?;
    let item_id = item.as_ref().map(|i| i.id.to_string());
    let mut data = listings(
        args.char.as_deref(),
        item_id.as_deref(),
        Some(&prices),
        context,
    )?;
    let mut used = sources(data.document())?;
    used.push(market_source.clone());
    data.set("sources", source_documents(used))?;
    let mut freshness = vec![market_source];
    freshness.extend(listing_sources(&data)?);
    let stale = is_stale(&freshness);
    let mut rows = listing_rows(&data)?;
    let mut document = data.into_document();
    if args.undercut {
        rows.retain(|row| row.view().undercut == Some(true));
    }
    let lines = crate::human::listings::lines(&rows, args.undercut);
    if args.undercut {
        document.set(
            "listings",
            Document::Array(rows.into_iter().map(Payload::into_document).collect()),
        )?;
    }
    disclose_item_source(&mut document, item.as_ref(), context)?;
    let mut output = CommandOutput::new(document, lines);
    output.stale = stale;
    Ok(output)
}

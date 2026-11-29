//! HF propagation conditions, from HamQSL's solar data feed (N0NBH): the solar
//! numbers and a day and night forecast for each group of bands.

use serde::Serialize;

pub const DOWNLOAD_URL: &str = "https://www.hamqsl.com/solarxml.php";

/// A forecast for a group of bands, e.g. "30m-20m" by day.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct BandCondition {
    /// The bands it covers, as the feed names them, e.g. "30m-20m".
    pub bands: String,
    /// "day" or "night".
    pub time: String,
    /// "Good", "Fair" or "Poor".
    pub rating: String,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Conditions {
    /// When the feed was updated, as it says, e.g. "29 Nov 2026 0017 GMT".
    pub updated: String,
    pub solar_flux: String,
    pub sunspots: String,
    pub a_index: String,
    pub k_index: String,
    pub xray: String,
    pub solar_wind: String,
    /// The interplanetary magnetic field's north-south part (Bz), in nT.
    pub bz: String,
    pub geomagnetic: String,
    pub noise: String,
    pub bands: Vec<BandCondition>,
}

/// Text of the first `<name>…</name>` in `xml`, trimmed.
fn tag(xml: &str, name: &str) -> String {
    let open = format!("<{name}>");
    let Some(start) = xml.find(&open).map(|i| i + open.len()) else { return String::new() };
    let Some(len) = xml[start..].find(&format!("</{name}>")) else { return String::new() };
    xml[start..start + len].trim().to_string()
}

/// An attribute's value in a tag's text, e.g. `name="80m-40m"`.
fn attr(tag_text: &str, name: &str) -> String {
    let key = format!("{name}=\"");
    tag_text
        .find(&key)
        .map(|i| &tag_text[i + key.len()..])
        .and_then(|rest| rest.find('"').map(|end| rest[..end].to_string()))
        .unwrap_or_default()
}

/// The conditions in the feed's XML, or None if it isn't the solar feed.
pub fn parse(xml: &str) -> Option<Conditions> {
    if !xml.contains("<solardata>") {
        return None;
    }
    let calc = tag(xml, "calculatedconditions");
    let bands = calc
        .split("<band ")
        .skip(1)
        .filter_map(|b| {
            let (head, rest) = b.split_once('>')?;
            let rating = rest.split_once("</band>")?.0.trim().to_string();
            let (bands, time) = (attr(head, "name"), attr(head, "time"));
            (!bands.is_empty() && !rating.is_empty()).then_some(BandCondition { bands, time, rating })
        })
        .collect();
    let c = Conditions {
        updated: tag(xml, "updated"),
        solar_flux: tag(xml, "solarflux"),
        sunspots: tag(xml, "sunspots"),
        a_index: tag(xml, "aindex"),
        k_index: tag(xml, "kindex"),
        xray: tag(xml, "xray"),
        solar_wind: tag(xml, "solarwind"),
        bz: tag(xml, "magneticfield"),
        geomagnetic: tag(xml, "geomagfield"),
        noise: tag(xml, "signalnoise"),
        bands,
    };
    (!c.solar_flux.is_empty() || !c.bands.is_empty()).then_some(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FEED: &str = r#"<?xml version="1.0" encoding="UTF-8" ?>
<solar>
	<solardata>
		<updated> 29 Nov 2026 0017 GMT</updated>
		<solarflux>91</solarflux>
		<aindex> 4</aindex>
		<kindex> 3</kindex>
		<xray>B3.3</xray>
		<sunspots>48</sunspots>
		<solarwind>609.7</solarwind>
		<magneticfield> -3.5</magneticfield>
		<calculatedconditions>
			<band name="80m-40m" time="day">Poor</band>
			<band name="30m-20m" time="day">Good</band>
			<band name="80m-40m" time="night">Fair</band>
			<band name="30m-20m" time="night">Good</band>
		</calculatedconditions>
		<geomagfield>UNSETTLD</geomagfield>
		<signalnoise>S2-S3</signalnoise>
	</solardata>
</solar>"#;

    #[test]
    fn reads_the_feed() {
        let c = parse(FEED).unwrap();
        assert_eq!(c.updated, "29 Nov 2026 0017 GMT");
        assert_eq!((c.solar_flux.as_str(), c.a_index.as_str(), c.k_index.as_str()), ("91", "4", "3"));
        assert_eq!((c.xray.as_str(), c.bz.as_str(), c.noise.as_str()), ("B3.3", "-3.5", "S2-S3"));
        assert_eq!(c.bands.len(), 4);
        assert_eq!(
            c.bands[2],
            BandCondition { bands: "80m-40m".into(), time: "night".into(), rating: "Fair".into() }
        );
    }

    #[test]
    fn rejects_other_pages() {
        assert!(parse("<html><body>429 Too Many Requests</body></html>").is_none());
        assert!(parse("<solar><solardata></solardata></solar>").is_none());
    }
}

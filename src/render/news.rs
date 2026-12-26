use super::canvas::{frame_width, percentage_pixels, Canvas};
use super::Pass;
use crate::data::CalendarSnapshot;
use crate::layout::{Layout, NewsLayout, PixelRegion};
use std::error::Error;

type AppResult<T> = Result<T, Box<dyn Error>>;

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_news(
    canvas: &mut Canvas,
    news_region: PixelRegion,
    padding: i32,
    layout: &Layout,
    news: &NewsLayout,
    calendar: Option<&CalendarSnapshot>,
    canvas_height: i32,
    pass: Pass,
) -> AppResult<()> {
    if pass.draws_static() {
        canvas.frame(
            news_region.x,
            news_region.y,
            news_region.width,
            news_region.height,
            frame_width(canvas_height),
            layout.panel,
            layout.background,
        );
    }
    if !pass.draws_dynamic() {
        return Ok(());
    }
    // The heading stays here: it changes when the data goes stale.
    let news_font = percentage_pixels(news.font_size, canvas_height);
    let weather_attribution = calendar.and_then(|snapshot| snapshot.weather_attribution.as_deref());
    let attribution_font = (news_font * 2 / 3).max(8);
    let attribution_height = if weather_attribution.is_some() {
        attribution_font + padding / 2
    } else {
        0
    };
    let news_content_bottom = news_region.y + news_region.height - padding - attribution_height;
    let news_x = news_region.x + padding;
    let news_width = (news_region.width - padding * 2).max(1);
    let mut news_text_y = news_region.y + padding;
    // The data file is past its refresh window: say so next to the heading.
    let stale = calendar.is_some_and(|snapshot| snapshot.stale);
    let heading = if stale && !news.stale_text.is_empty() {
        format!("{}　・{}", news.title, news.stale_text)
    } else {
        news.title.clone()
    };
    canvas.system_text(
        news_x,
        news_text_y,
        news_width,
        news_font,
        if stale { layout.warning } else { layout.accent },
        &heading,
    )?;
    news_text_y += news_font + padding;
    let headlines = calendar
        .map(|snapshot| snapshot.news.as_slice())
        .unwrap_or(&[]);
    if headlines.is_empty() {
        if news_text_y + news_font + 8 <= news_content_bottom {
            canvas.system_text(
                news_x,
                news_text_y,
                news_width,
                news_font,
                layout.muted,
                &news.empty_text,
            )?;
        }
    } else {
        let row_height = news_font + padding / 2;
        let rows = news_rows_that_fit(news_content_bottom - news_text_y, news_font, row_height);
        let columns = i32::from(news.columns.max(1));
        let column_gap = padding * 3;
        let column_width = ((news_width - column_gap * (columns - 1)) / columns).max(1);
        let shown = headlines
            .len()
            .min(news.max_items)
            .min(rows * columns as usize);
        // Fill the columns evenly (e.g. 9 + 9) instead of the first one full.
        let rows = shown.div_ceil(columns as usize).max(1);
        // Hairline between columns, halfway through the gap.
        let divider_color = layout.panel;
        for column in 1..columns {
            canvas.rect(
                news_x + column * (column_width + column_gap) - column_gap / 2,
                news_text_y,
                1,
                rows as i32 * row_height - padding / 2,
                divider_color,
            );
        }
        for (index, headline) in headlines.iter().take(shown).enumerate() {
            let column = (index / rows) as i32;
            let row = (index % rows) as i32;
            canvas.system_text(
                news_x + column * (column_width + column_gap),
                news_text_y + row * row_height,
                column_width,
                news_font,
                layout.text,
                headline,
            )?;
        }
    }
    if let Some(attribution) = weather_attribution {
        let attribution_y = news_region.y + news_region.height - padding - attribution_font;
        canvas.system_text(
            news_x,
            attribution_y,
            news_width,
            attribution_font,
            layout.muted,
            attribution,
        )?;
    }
    Ok(())
}

/// Headline rows that fit in `height`, keeping the 8 px bottom margin the
/// other text lines use.
pub(super) fn news_rows_that_fit(height: i32, font: i32, row_height: i32) -> usize {
    if height < font + 8 || row_height < 1 {
        return 0;
    }
    ((height - font - 8) / row_height + 1) as usize
}

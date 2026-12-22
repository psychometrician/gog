# book/R/data.R
# The example data frames the book's chapters share — read from book/data/*.csv.
#
# Sourced by book/R/setup.R, in every chapter. It *reads*; it does not build. The frames are built by book/R/make-data.R,
# which is run by hand and is the only file that needs the `gapminder` package
# or R's `datasets`. Spec §20, "The cast is fetched, not shipped", has the
# ruling and the reasons.
#
# The point of the split is that the reader gets the same table the book drew.
# The CSVs are published with the site, so `data(gapminder_2007) + point +
# x(gdp) + y(life)` is reproducible from any of the four languages rather than
# only on the author's machine. See the "The book's data" chapter, which shows
# the same read in R, Python, Julia and JavaScript.
#
# CSV carries no types, so two things are restored here, and both are restored
# by every reader in every language — which is why the chapter shows them
# rather than hiding them:
#
#   * **Declared category order.** Each column declared below with
#     `.gog_ordered()` is a factor whose level order is the point: the compass
#     runs N, NE, E …, not alphabetically; the waterfall runs Opening → Closing. Order lost is a plot silently rearranged, which
#     this project has already been bitten by once, when a Julia column's
#     declared order was lost on assignment to a `Dict`.
#   * **Labels that look like numbers.** `census$age` is "0", "5", "10" …,
#     `gm_eras$era` is "1957", and `sessions$session` is "01". Every CSV reader
#     in every language turns those into numbers unless told not to, and "01"
#     comes back as 1. They are read as text on purpose.

# The book is rendered with the working directory set to the chapter's own
# folder, so the path is found rather than assumed: the search walks up until
# `gog-cli/` marks the repository root — the same marker setup.R uses, so the
# two cannot disagree about where they are. The walk starts at "." and goes up
# three levels, which is wider than `book/*/` needs; it stays that way because a
# caller sourcing this from anywhere in the tree is the case it was written for.
.gog_book_data <- local({
  # A translated edition renders from a copy of `book/` with no repository
  # above it, and names the root instead (setup.R reads the same variable).
  given <- Sys.getenv("GOG_PROJECT_ROOT")
  if (nzchar(given))
    return(normalizePath(file.path(given, "book", "data"), mustWork = TRUE))
  for (up in c(".", "..", "../..", "../../..")) {
    if (dir.exists(file.path(up, "gog-cli")))
      return(normalizePath(file.path(up, "book", "data"), mustWork = TRUE))
  }
  stop("book/R/data.R: cannot find the repository root from ", getwd(),
       "\n  Looked for a `gog-cli/` directory at ., .., ../.. and ../../..")
})

# `chr` names the columns that must not be guessed. Everything else is left to
# read.csv, which gets text right on its own and numbers right where R has a
# long double. **Where it has none** (R on Apple silicon), read.csv reads a
# number written with 17 digits one step off, and the book drew 775 of its
# tables' values that way, while every other binding, and the book built on
# Linux, read the value the text names. So there each column of numbers is read
# again from its text by the package's `exact_numbers()`, as `gog_table()` reads
# a published table (ruled 2026-12-18).
.gog_read <- function(name, chr = character()) {
  cc <- NA
  if (length(chr)) cc <- stats::setNames(rep("character", length(chr)), chr)
  path <- file.path(.gog_book_data, paste0(name, ".csv"))
  if (capabilities("long.double") || !exists("exact_numbers", mode = "function")) {
    return(read.csv(path, stringsAsFactors = FALSE, check.names = FALSE,
                    colClasses = cc, na.strings = ""))
  }
  lines <- readLines(path, warn = FALSE, encoding = "UTF-8")
  exact_numbers(read.csv(text = lines, stringsAsFactors = FALSE, check.names = FALSE,
                         colClasses = cc, na.strings = "", encoding = "UTF-8"), lines)
}

# A factor whose level order is declared rather than discovered.
.gog_ordered <- function(x, levels) factor(x, levels = levels)

# -- gapminder ---------------------------------------------------------------
gm_all         <- .gog_read("gm_all")
gapminder_2007 <- .gog_read("gapminder_2007")
gapminder_asia <- .gog_read("gapminder_asia")
gm_continents  <- .gog_read("gm_continents")
continents_2007 <- .gog_read("continents_2007")
continent_means <- .gog_read("continent_means")
life_ranges    <- .gog_read("life_ranges")
gm_asia        <- .gog_read("gm_asia")
gm_europe      <- .gog_read("gm_europe")
three_continents <- .gog_read("three_continents")
gm_sizes       <- .gog_read("gm_sizes")
gm_landlocked  <- .gog_read("gm_landlocked")
gm_populous    <- .gog_read("gm_populous")
gm_top         <- .gog_read("gm_top")
gm_past60      <- .gog_read("gm_past60")
two_readings   <- .gog_read("two_readings")
recent         <- .gog_read("recent")
gm_logged      <- .gog_read("gm_logged")
asia_2007      <- .gog_read("asia_2007")

# `period` names four years, so it is a label read as text, in time order.
gm_four <- .gog_read("gm_four", chr = "period")
gm_four$period <- .gog_ordered(gm_four$period, c("1952", "1972", "1992", "2007"))

# -- What the extensions compute (coverage.qmd) ------------------------------
petal_brackets <- .gog_read("petal_brackets")
petal_stars    <- .gog_read("petal_stars")
lung_survival  <- .gog_read("lung_survival")
lung_at_risk   <- .gog_read("lung_at_risk")
news_counts    <- .gog_read("news_counts")
news_members   <- .gog_read("news_members")
news_links     <- .gog_read("news_links")
nyc_horizon    <- .gog_read("nyc_horizon")
gm_europe_cdf  <- .gog_read("gm_europe_cdf")

# -- Four experiments (cookbook/experiments.qmd) -----------------------------
# The dose is three categories in their own order, and a patient or a chick is
# named by a number written as text, which only tells one apart from another.
plants       <- .gog_read("plants")
plant_tests  <- .gog_read("plant_tests")
tooth_growth <- .gog_read("tooth_growth", chr = "dose")
tooth_growth$dose <- .gog_ordered(tooth_growth$dose, c("0.5", "1", "2"))
sleep_trial  <- .gog_read("sleep_trial", chr = "patient")
chicks       <- .gog_read("chicks", chr = "chick")

gm_eras <- .gog_read("gm_eras", chr = "era")
gm_eras$era <- .gog_ordered(gm_eras$era, c("1957", "2007"))

# Twelve Asian countries, in the three shapes the comparing-categories recipes
# draw. `rank` is text already ("1st"), and declared so that the bump chart's
# order does not rest on the file's row order; `year` in the two-year frame is a
# label, as `era` is above.
gm_twelve      <- .gog_read("gm_twelve")
gm_twelve$rank <- .gog_ordered(gm_twelve$rank, paste0(1:12, c("st", "nd", "rd", rep("th", 9))))
gm_twelve_2007 <- .gog_read("gm_twelve_2007")
gm_twelve_ends <- .gog_read("gm_twelve_ends", chr = "year")
gm_twelve_ends$year <- .gog_ordered(gm_twelve_ends$year, c("1952", "2007"))
# The same twelve beside each year's world median, for the above-and-below
# recipes. `side` needs no declared order: Japan's first row is Above.
gm_twelve_gap  <- .gog_read("gm_twelve_gap")

# -- Single-frame examples ---------------------------------------------------
iris_flowers  <- .gog_read("iris_flowers")
petals        <- .gog_read("petals")
iris_predicted <- .gog_read("iris_predicted")
species_means <- .gog_read("species_means")
iris_measurements <- .gog_read("iris_measurements")
japan_measures <- .gog_read("japan_measures")
score_band    <- .gog_read("score_band")
medals        <- .gog_read("medals")
actuals       <- .gog_read("actuals")
forecast      <- .gog_read("forecast")
forecast_bands <- .gog_read("forecast_bands")
forecast_from_2024 <- .gog_read("forecast_from_2024")
life_bands    <- .gog_read("life_bands")
milestones    <- .gog_read("milestones")
speed_target  <- .gog_read("speed_target")
quarterly     <- .gog_read("quarterly")
recessions    <- .gog_read("recessions")
target_band   <- .gog_read("target_band")
spending      <- .gog_read("spending")
commutes      <- .gog_read("commutes")
tide          <- .gog_read("tide")
day_cycle     <- .gog_read("day_cycle")
maunga_whau   <- .gog_read("maunga_whau")
peak          <- .gog_read("peak")
band          <- .gog_read("band")
crop_response <- .gog_read("crop_response")
relief        <- .gog_read("relief")
coarse        <- .gog_read("coarse")
fine          <- .gog_read("fine")
descent_surface <- .gog_read("descent_surface")
descent_steps <- .gog_read("descent_steps")
nutrients     <- .gog_read("nutrients")
nutrient_scores <- .gog_read("nutrient_scores")
food_groups    <- .gog_read("food_groups")
thermals      <- .gog_read("thermals")
thermal_marks <- .gog_read("thermal_marks")

# `moment` is `second` as a label, so a facet can name one panel per moment.
thermal_moments <- .gog_read("thermal_moments", chr = "moment")
thermal_moments$moment <- .gog_ordered(thermal_moments$moment,
                                       as.character(sort(unique(thermal_moments$second))))
policy_rates  <- .gog_read("policy_rates")
inventory     <- .gog_read("inventory")

# -- The frames whose category order is the point ----------------------------
census <- .gog_read("census", chr = "age")
census$age <- .gog_ordered(census$age, as.character(seq(0, 85, by = 5)))
census_busan <- .gog_read("census_busan", chr = "age")
census_busan$age <- .gog_ordered(census_busan$age, as.character(seq(0, 85, by = 5)))
census_seoul <- .gog_read("census_seoul", chr = "age")
census_seoul$age <- .gog_ordered(census_seoul$age, as.character(seq(0, 85, by = 5)))

trade_partners <- .gog_read("trade_partners")

# The fifteen economies of `trade_partners`, one row each: Network's node table.
trade_countries <- .gog_read("trade_countries")
more_countries <- .gog_read("more_countries")

# A month of a household's money as links, the layered flow's table.
budget <- .gog_read("budget")

titanic <- .gog_read("titanic")
titanic$class    <- .gog_ordered(titanic$class, c("1st", "2nd", "3rd", "Crew"))
titanic$survived <- .gog_ordered(titanic$survived, c("Yes", "No"))

winds <- .gog_read("winds")
winds$direction <- .gog_ordered(winds$direction,
                                c("N", "NE", "E", "SE", "S", "SW", "W", "NW"))
winds$season <- .gog_ordered(winds$season, c("Summer", "Winter"))

# Florence Nightingale's table of the British army's deaths in the Crimean War,
# April 1854 to March 1856. Her year of the war starts in April, as her diagram
# does, and her three causes keep the order of her legend.
nightingale <- .gog_read("nightingale")
nightingale$month <- .gog_ordered(nightingale$month,
  c("Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec", "Jan", "Feb", "Mar"))
nightingale$cause <- .gog_ordered(nightingale$cause, c("Disease", "Wounds", "Other"))

listening <- .gog_read("listening")
listening$genre <- .gog_ordered(listening$genre,
                                c("Folk", "Jazz", "Techno", "Ambient"))

cashflow <- .gog_read("cashflow")
cashflow$step <- .gog_ordered(
  cashflow$step, c("Opening", "Sales", "Refunds", "Costs", "Tax", "Closing"))

sessions <- .gog_read("sessions", chr = "session")
sessions$session <- .gog_ordered(sessions$session, sprintf("%02d", 1:14))
sessions$day <- as.Date(sessions$day)

# The Bar chapter's funnel: people at each stage, from two sources.
sales_funnel <- .gog_read("sales_funnel")
sales_funnel$stage <- .gog_ordered(sales_funnel$stage,
  c("Website visit", "Downloads", "Potential customers", "Requested price",
    "Invoice sent"))
sales_funnel$source <- .gog_ordered(sales_funnel$source, c("Search", "Referral"))

# The Zone chapter's schedule and candles, and the Bar chapter's income statement
# for the waterfall.
schedule <- .gog_read("schedule")
schedule$task <- .gog_ordered(schedule$task,
  c("Plan", "Design", "Build", "Test", "Launch"))

.items <- c("Revenue", "Cost of goods", "Operating costs", "Interest",
            "Other income", "Tax")
income <- .gog_read("income")
income$item <- .gog_ordered(income$item, .items)

candles <- .gog_read("candles", chr = "session")
candles$session <- .gog_ordered(candles$session, sprintf("%02d", 1:14))
candles$day <- as.Date(candles$day)

ripples <- .gog_read("ripples")
ripples$tank <- .gog_ordered(ripples$tank, c("Shallow", "Deep"))

quakes_fiji <- .gog_read("quakes_fiji")
quakes_fiji$depth_class <- .gog_ordered(
  quakes_fiji$depth_class,
  c("shallow, 0-70 km", "intermediate, 70-300 km", "deep, 300-700 km"))

# The EPA's fuel economy figures for 38 car models, from ggplot2. `cyl` is a
# number of cylinders the book facets by, a category, so it is text, in the order
# of the count.
mpg <- .gog_read("mpg", chr = "cyl")
mpg$cyl <- .gog_ordered(mpg$cyl, c("4", "5", "6", "8"))

# The weight, depth and price of 53,940 diamonds, from ggplot2.
diamonds <- .gog_read("diamonds")

# The world's coastlines and borders, one row per vertex. `piece` is the ring a
# vertex belongs to and is what `group()` splits on: a country is not always one
# closed shape, since islands are separate rings and a country wholly inside
# another is a ring of its own. It is text rather than a number because `group`
# takes a category, and a ring number is a name rather than a quantity.
world_borders <- .gog_read(
  "world_borders", chr = c("country", "continent", "piece"))

# The outline with life expectancy joined on, in 2007 and in both eras, and the
# two countries of the enclave example. `era` names a year, so it is text.
filled  <- .gog_read("filled", chr = c("country", "continent", "piece"))
eras    <- .gog_read("eras", chr = c("country", "continent", "piece", "era"))
enclave <- .gog_read("enclave", chr = c("country", "continent", "piece"))
greenland_africa <- .gog_read("greenland_africa", chr = c("country", "piece", "region"))

# Two public records rather than tables written for the book, downloaded by
# fetch-data.R: NOAA's positions of every storm that reached hurricane strength
# from 1980 to 2025, and the US Geological Survey's earthquakes of 2011. The
# months run in calendar order and the categories in the order of the scale,
# and a CSV records neither.
cyclones <- .gog_read("cyclones")
cyclones$month    <- .gog_ordered(cyclones$month, month.abb)
cyclones$category <- .gog_ordered(cyclones$category, c("1 or 2", "3 or 4", "5"))
# The same storms counted by month, category and hemisphere. `category` holds
# the digits 1 to 5 as text, because each names a category rather than a count.
storm_seasons <- .gog_read("storm_seasons", chr = "category")
storm_seasons$month    <- .gog_ordered(storm_seasons$month, month.abb)
storm_seasons$category <- .gog_ordered(storm_seasons$category, as.character(1:5))

quakes_2011 <- .gog_read("quakes_2011")
quakes_2011$week <- as.Date(quakes_2011$week)
quakes_2011$age  <- .gog_ordered(
  quakes_2011$age, c("this week", "1 week ago", "2 weeks ago", "3 weeks ago"))

# The counties of the lower 48 states and DC, one row per vertex as in
# `world_borders`, with each county's 2023 poverty rate on every row of its
# outline, so a map needs no join. From the Census Bureau, by fetch-data.R.
us_counties <- .gog_read("us_counties", chr = c("county", "piece"))

# Ohio's 88 counties once for each of three presidential elections, with the
# percent of each county's voting-age citizens who voted on every row of its
# outline. From the Election Assistance Commission and the Census Bureau, by
# fetch-data.R. `election` is text, because a facet strip names it.
ohio_turnout <- .gog_read("ohio_turnout", chr = c("county", "piece", "election"))

six_weeks <- .gog_read("six_weeks")
six_weeks$day     <- as.Date(six_weeks$day)
six_weeks$weekday <- .gog_ordered(
  six_weeks$weekday, c("Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"))
six_weeks$week <- .gog_ordered(six_weeks$week, paste("Week", 1:6))

# -- The chapters' own small tables ------------------------------------------
# Each of these was typed into the chunk that draws it until the chapter lost
# its Python, Julia and JavaScript tabs over it: a table written inside a chunk
# is a table only R can spell. Ten stayed behind in their chapters, where the
# typing is the lesson rather than the setup.
channel_sales     <- .gog_read("channel_sales")
team_trend        <- .gog_read("team_trend")
world_median      <- .gog_read("world_median")
flight            <- .gog_read("flight")
cities            <- .gog_read("cities")
routes            <- .gog_read("routes")
equator           <- .gog_read("equator")
meridian_circle   <- .gog_read("meridian_circle")
meridians         <- .gog_read("meridians")
population_spikes <- .gog_read("population_spikes")
capitals          <- .gog_read("capitals")
far_north         <- .gog_read("far_north")
departments       <- .gog_read("departments")
tenure            <- .gog_read("tenure")
small_samples     <- .gog_read("small_samples")
coefs             <- .gog_read("coefs")
scrambled         <- .gog_read("scrambled")
botswana_arrow    <- .gog_read("botswana_arrow")
botswana_label    <- .gog_read("botswana_label")
spiral            <- .gog_read("spiral")
income_note       <- .gog_read("income_note")
sales_box         <- .gog_read("sales_box")
receipts          <- .gog_read("receipts")
depth_readings    <- .gog_read("depth_readings")
octaves           <- .gog_read("octaves")
decay             <- .gog_read("decay")
medal_repeats     <- .gog_read("medal_repeats")
drawdown          <- .gog_read("drawdown")
mixed_signs       <- .gog_read("mixed_signs")

# The two that carry a moment rather than a number, restored the way
# `six_weeks$day` is. A CSV holds the text; the class is put back here, and
# `monitoring` is read in UTC because that is the zone it was written in.
revenue <- .gog_read("revenue")
revenue$day <- as.Date(revenue$day)

monitoring <- .gog_read("monitoring")
monitoring$at <- as.POSIXct(monitoring$at, tz = "UTC")

# The assertions that used to guard the construction still guard the read: a
# truncated or mis-parsed CSV fails here rather than in a plot.
stopifnot(
  nrow(gm_europe) == 30,
  nrow(three_continents) == 107,
  nrow(gm_sizes) == 142,
  nrow(gm_landlocked) == 142, sum(gm_landlocked$landlocked) == 26,
  nrow(gm_top) == 120, nrow(gm_four) == 142 * 4, !anyNA(gm_four$period),
  nrow(petals) == 100, nrow(iris_measurements) == 600, !anyNA(thermal_moments$moment),
  nrow(enclave) > 0, all(greenland_africa$region %in% c("Greenland", "Africa")), all(c("1957", "2007") %in% eras$era),
  nrow(gm_populous) == 10,
  nrow(gm_twelve) == 144, nrow(gm_twelve_2007) == 12, nrow(gm_twelve_ends) == 24,
  nrow(continents_2007) == 5, sum(continents_2007$countries) == 142,
  nrow(life_ranges) == 5, sum(life_ranges$countries) == 142,
  nrow(gm_twelve_gap) == 144,
  !anyNA(gm_twelve$rank), !anyNA(gm_twelve_ends$year),
  length(unique(gapminder_asia$country)) == 5,
  length(unique(gm_asia$country)) == 33,
  nrow(quakes_fiji) == 1000,
  !anyNA(quakes_fiji$depth_class),
  nrow(mpg) == 234, !anyNA(mpg$cyl),
  nrow(diamonds) == 53940,
  !anyNA(census$age), nrow(census_busan) == 18, nrow(census_seoul) == 18,
  !anyNA(census_busan$age), !anyNA(census_seoul$age),
  !anyNA(winds$direction),
  !anyNA(six_weeks$day),
  !anyNA(revenue$day),
  !anyNA(monitoring$at),
  inherits(monitoring$at, "POSIXct"),
  nrow(population_spikes) == 120,
  length(unique(cyclones$storm)) == 2174,
  !anyNA(cyclones$month), !anyNA(cyclones$category),
  sum(quakes_2011$age == "this week") == 2701,
  !anyNA(quakes_2011$week), !anyNA(quakes_2011$age),
  length(unique(world_borders$country)) == 176,
  # Every ring closes on the vertex it started from, or the outline is drawn
  # with a gap in it and the map quietly looks broken.
  all(vapply(split(world_borders, world_borders$piece), function(p)
    p$lon[1] == p$lon[nrow(p)] && p$lat[1] == p$lat[nrow(p)], logical(1)))
)

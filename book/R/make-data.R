# book/R/make-data.R — the generator. Run it by hand; nothing sources it.
#
#     Rscript book/R/make-data.R
#
# This file *builds* the book's example frames and writes them to `book/data/`
# as CSV. `book/R/data.R`, which the chapters and the notebook do source, only
# reads those CSVs back. The split is spec §20, "The cast is fetched, not
# shipped": one canonical CSV per frame, published with the book, so a reader in
# any of the four languages can fetch the same table the manual drew.
#
# Until 2026-07-28 this file *was* `data.R` and ran on every render, which is
# why a reader who installed gog could not reproduce the manual's first
# sentence: `gapminder_2007` existed only inside an `include: false` chunk on
# the author's machine.
#
# Two dependencies live here and nowhere else, which is the point of the split:
# `gapminder`, and R's own `datasets` for iris/volcano/quakes. The book no
# longer needs either at render time.
#
# A second copy of `medals` living in the notebook would drift from the prose
# that describes it, and the drift would be silent — which is the same failure
# `gapminder_asia` already had once, below.

# -- gapminder (2007 snapshot, readable column names) -----------------------
library(gapminder, warn.conflicts = FALSE, quietly = TRUE)

gm_all <- as.data.frame(gapminder::gapminder)
gm_all$continent  <- as.character(gm_all$continent)
gm_all$country    <- as.character(gm_all$country)
names(gm_all)[names(gm_all) == "gdpPercap"] <- "gdp"
names(gm_all)[names(gm_all) == "lifeExp"]   <- "life"
names(gm_all)[names(gm_all) == "pop"]       <- "population"

gapminder_2007 <- gm_all[gm_all$year == 2007, ]

# -- Two eras, side by side (dodge / grouped examples) ----------------------
# A second *categorical* dimension over the same continents, so a color split
# has something to set beside itself. `era` is a factor, not the numeric `year`,
# so the split is discrete (a palette, not a ramp) — exactly what `dodge` sorts
# out into side-by-side groups.
gm_eras <- gm_all[gm_all$year %in% c(1957, 2007), ]
gm_eras$era <- factor(gm_eras$year)

# -- One row per continent, with its count and its mean gdp (Transforms) -----
# `point * count + x(continent) + size(gdp)` is refused: the counted rows hold
# no `gdp`, and choosing a mean for the reader would be a reduction nobody
# wrote. The refusal's direction is a table like this one, made before drawing:
# each continent's number of countries and its mean `gdp` (a per-person figure,
# so a sum would mean nothing), drawn with `point` and no `count`. Continents in
# the order `gapminder_2007` first names them, which is the order `count` draws.
.cont <- unique(gapminder_2007$continent)
continents_2007 <- data.frame(
  continent = .cont,
  countries = as.integer(table(gapminder_2007$continent)[.cont]),
  mean_gdp  = round(as.numeric(tapply(gapminder_2007$gdp, gapminder_2007$continent, base::mean)[.cont])),
  stringsAsFactors = FALSE
)
stopifnot(nrow(continents_2007) == 5, sum(continents_2007$countries) == 142)

# Each continent's mean life expectancy in 2007, one row per continent, for the
# rule chapter's per-panel reference line: a rule takes no transform, so the
# means are computed here and the rule draws them.
continent_means <- data.frame(
  continent = .cont,
  life      = round(as.numeric(tapply(gapminder_2007$life, gapminder_2007$continent, base::mean)[.cont]), 1),
  stringsAsFactors = FALSE
)
stopifnot(nrow(continent_means) == 5)

# Each continent's lowest and highest life expectancy in 2007, with its number of
# countries, one row per continent (Interval). `interval * range` draws the same
# whiskers, but its rows are each whisker's two ends and hold no `countries`, so
# `size(countries)` there is refused. With one row for each whisker, made before
# drawing, `interval * bounds(lowest, highest)` gives each whisker a width or an
# opacity from its own row.
life_ranges <- data.frame(
  continent = .cont,
  lowest    = as.numeric(tapply(gapminder_2007$life, gapminder_2007$continent, base::min)[.cont]),
  highest   = as.numeric(tapply(gapminder_2007$life, gapminder_2007$continent, base::max)[.cont]),
  countries = as.integer(table(gapminder_2007$continent)[.cont]),
  stringsAsFactors = FALSE
)
stopifnot(nrow(life_ranges) == 5, sum(life_ranges$countries) == 142)

# -- Three continents' life expectancy over time (ribbon / spread bands) ----
# A ribbon's `range` reduces the many countries in a continent-year to a low and
# a high, so a band needs several observations per (year, group) — a lone series
# would collapse to a zero-width band. Three continents keep the split legible.
gm_continents <- gm_all[gm_all$continent %in% c("Americas", "Europe", "Asia"), ]

# -- Asia over time, one row per country (the heatmap) ----------------------
# gapminder's own Asia: 33 countries at every fifth year from 1952 to 2007,
# eleven of them in Western Asia, the Middle East, which is where the UN's
# regions put them too. Few enough rows to name each one in a heatmap, which the
# whole table's 142 are not, and too many for a line chart to stay readable.
gm_asia <- gm_all[gm_all$continent == "Asia", ]
stopifnot(length(unique(gm_asia$country)) == 33, nrow(gm_asia) == 33 * 12)

# -- Europe in 2007 (the dot plot: one continuous column at small n) --------
# Thirty rows, which is the size the dot plot exists for — few enough that a
# histogram's bin width invents or hides structure and a density estimate is
# guessing, yet every observation still fits on the page as its own dot. The
# whole-world frame (142) makes a handsome dot plot too, but it cannot make the
# argument, because at 142 rows the summaries are fine.
gm_europe <- gapminder_2007[gapminder_2007$continent == "Europe", ]
stopifnot(nrow(gm_europe) == 30)

# -- Africa, the Americas and Europe in 2007 (a faceted histogram) ----------
# Three continents whose life expectancies sit far apart, so stacked panels show
# one shared set of bins and one shared density bandwidth.
#
# This table and the others marked "built here, not in the chapter" were once
# subset or computed inside the chunk that draws them. A chunk that reshapes a
# table in R can only be shown in R: the translators spell a sentence and a
# `data.frame()`, not R's subsetting. So the final table is built here, and the
# chunk is the sentence alone, in all four languages.
three_continents <- gapminder_2007[gapminder_2007$continent %in% c("Africa", "Americas", "Europe"), ]
stopifnot(nrow(three_continents) == 107)

# -- The 2007 countries cut into small and large (a crossed grid) -----------
# A crossing draws a panel for every pair of categories, even a pair with no
# rows. Oceania has no country of 50 million people or more, so crossing
# `continent` with `country_size` leaves one panel empty, and the faceting
# chapter shows it. The cut is also the fix the facet refusal offers for a
# continuous column: named groups, such as small and large.
gm_sizes <- gapminder_2007
gm_sizes$country_size <- ifelse(gm_sizes$population >= 50e6, "large", "small")
stopifnot(nrow(gm_sizes) == 142,
          !any(gm_sizes$continent == "Oceania" & gm_sizes$country_size == "large"))

# -- The 2007 countries with a column of TRUE and FALSE ----------------------
# A column of TRUE and FALSE is a column of two categories, and the channels
# chapter colors one with a named palette. `landlocked` is TRUE for the 26
# countries with no coastline in 2007, Serbia among them since Montenegro left
# in 2006, and Ethiopia since Eritrea did in 1993. Every name is checked
# against the table, so a renamed country stops the build instead of turning
# FALSE. The `TRUE` rows come last, so their points are drawn over the others:
# in country order Austria's point was hidden under the Netherlands'.
gm_landlocked <- gapminder_2007
.landlocked <- c(
  "Afghanistan", "Austria", "Bolivia", "Botswana", "Burkina Faso", "Burundi",
  "Central African Republic", "Chad", "Czech Republic", "Ethiopia", "Hungary",
  "Lesotho", "Malawi", "Mali", "Mongolia", "Nepal", "Niger", "Paraguay",
  "Rwanda", "Serbia", "Slovak Republic", "Swaziland", "Switzerland", "Uganda",
  "Zambia", "Zimbabwe")
stopifnot(all(.landlocked %in% gm_landlocked$country))
gm_landlocked$landlocked <- gm_landlocked$country %in% .landlocked
gm_landlocked <- gm_landlocked[order(gm_landlocked$landlocked), ]
stopifnot(nrow(gm_landlocked) == 142, sum(gm_landlocked$landlocked) == 26)

# -- The ten most populous countries of 2007 (naming a few rows) ------------
# A label layer over a fuller table: `text * repel` names these ten over the
# 142 dots of `gapminder_2007`, the usual way to label a large scatter. Chosen
# by a rule the prose can state, not by hand, and ordered by that rule, since
# `repel` settles overlaps in row order.
gm_populous <- gapminder_2007[order(-gapminder_2007$population), ][1:10, ]
stopifnot(nrow(gm_populous) == 10)

# -- The same ten countries in every year (folding a line of panels) --------
# Built here, not in the chapter. A facet by country makes ten panels in one
# line, too narrow to read until `wrap` folds them.
gm_top <- gm_all[gm_all$country %in% gm_populous$country, ]
stopifnot(nrow(gm_top) == 120)

# -- Four years from 1952 to 2007, and the rows past 60 (play) --------------
# Built here, not in the chapter. `period` is the year as a label, because a
# facet column names its panels and `year` holds numbers.
gm_four <- gm_all[gm_all$year %in% c(1952, 1972, 1992, 2007), ]
gm_four$period <- factor(gm_four$year)
stopifnot(nrow(gm_four) == 142 * 4)
gm_past60 <- gm_all[gm_all$life > 60, ]

# -- Too few rows for a fit (Transforms) -------------------------------------
# Built here, not in the chapter. France's last two years, and every country's
# last two: a table with 284 rows still holds only two per country.
two_readings <- gm_all[gm_all$country == "France" & gm_all$year >= 2002, ]
recent <- gm_all[gm_all$year >= 2002, ]
stopifnot(nrow(two_readings) == 2, nrow(recent) == 284)

# -- One country, two measures in different units (Encoding scope) -----------
# Built here, not in the chapter. Japan's life expectancy in years and GDP per
# person in dollars, one row for each year and measure, so that `| facet(type)`
# gives each measure a panel and `free = TRUE` fits each panel's axis to its own
# units. `type` runs life first, so the life panel comes first.
.japan <- gm_all[gm_all$country == "Japan", ]
japan_measures <- data.frame(
  year  = rep(.japan$year, times = 2),
  type  = rep(c("life", "gdp"), each = nrow(.japan)),
  value = c(round(.japan$life, 1), round(.japan$gdp))
)
stopifnot(nrow(japan_measures) == 24)
rm(.japan)

# -- Income in log units, taken in the table (Scales) -----------------------
# Built here, not in the chapter. The log is taken before the plot rather than by
# the scale, so the chapter can show both draw one shape with different numbers.
gm_logged <- gapminder_2007
gm_logged$log_gdp <- log10(gm_logged$gdp)

# -- Twelve Asian countries compared (the comparing-categories recipes) -----
# East, Southeast and South Asia, chosen by hand so that the ranks move: Korea
# climbs from 8th to 4th, and China from 10th to 5th in ten years. Three shapes of
# one table, because gog has no filter and a recipe should not open on one:
# every year with its rank, 2007 alone, and the two ends of the period.
#
# `rank` is written 1st to 12th, text that no reader turns into a number, so a
# bump chart can put 1st at the top of a categorical axis. Every frame is sorted
# by year and then by rank, so `rank` and `country` first appear in rank order:
# each country takes the same color in every recipe, and the legend reads in
# 1952's order. `year` in the two-year frame is text for the same reason as
# `gm_eras$era`: two years are two categories, not a ramp from 1952 to 2007.
.twelve <- c("Japan", "Hong Kong, China", "Singapore", "Taiwan", "Korea, Rep.",
             "Malaysia", "China", "Vietnam", "Thailand", "Philippines",
             "Indonesia", "India")
.ordinal <- function(n) paste0(n, ifelse(n %in% 11:13, "th",
                                         c("th", "st", "nd", "rd", rep("th", 6))[n %% 10 + 1]))
gm_twelve <- gm_all[gm_all$country %in% .twelve, c("country", "year", "life")]
.place <- ave(-gm_twelve$life, gm_twelve$year,
              FUN = function(v) rank(v, ties.method = "first"))
gm_twelve$rank <- .ordinal(.place)
gm_twelve <- gm_twelve[order(gm_twelve$year, .place), ]
rownames(gm_twelve) <- NULL
gm_twelve_2007 <- gm_twelve[gm_twelve$year == 2007, c("country", "life")]
gm_twelve_ends <- gm_twelve[gm_twelve$year %in% c(1952, 2007), c("country", "year", "life")]
gm_twelve_ends$year <- factor(gm_twelve_ends$year)
rownames(gm_twelve_2007) <- rownames(gm_twelve_ends) <- NULL
stopifnot(nrow(gm_twelve) == 12 * 12, nrow(gm_twelve_2007) == 12,
          nrow(gm_twelve_ends) == 24, setequal(gm_twelve$country, .twelve))

# -- The twelve against the world (the above-and-below recipes) -------------
# Each country's life expectancy beside that year's world median, the middle of
# all 142 countries, and the gap between them. The reference moves every year,
# so the table carries it, as `gm_twelve` carries `rank`: a median per year is a
# group-by, and two of the four host languages have no word for one.
#
# `world` is rounded to two decimals and `gap` is computed from the rounded
# value, so the subtraction a reader checks on the table view comes out exact.
# 2007's median rounds to 71.94, the number the 2007 recipes subtract. `side` is
# text because a bar's color takes a category. Rows run country by country in
# 2007's order, so the panels of a faceted plot follow the 2007 ranking, and
# Japan's first row puts Above first, the color it takes in the 2007 recipes.
.world <- tapply(gm_all$life, gm_all$year, stats::median)
gm_twelve_gap <- gm_twelve[, c("country", "year", "life")]
gm_twelve_gap$world <- round(unname(.world[as.character(gm_twelve_gap$year)]), 2)
gm_twelve_gap$gap <- round(gm_twelve_gap$life - gm_twelve_gap$world, 3)
gm_twelve_gap$side <- ifelse(gm_twelve_gap$gap >= 0, "Above", "Below")
gm_twelve_gap <- gm_twelve_gap[order(match(gm_twelve_gap$country, gm_twelve_2007$country),
                                     gm_twelve_gap$year), ]
rownames(gm_twelve_gap) <- NULL
stopifnot(nrow(gm_twelve_gap) == 144, length(.world) == 12,
          gm_twelve_gap$world[gm_twelve_gap$year == 2007][1] == 71.94,
          gm_twelve_gap$side[1] == "Above")

# -- Five Asian countries over time (line chart examples) -------------------
# gapminder spells it "Korea, Rep."; asking for "South Korea" matched nothing
# and this frame quietly held four countries while claiming five.
asia_five <- c("China", "India", "Japan", "Korea, Rep.", "Indonesia")
gapminder_asia <- gm_all[gm_all$country %in% asia_five, ]
stopifnot(length(unique(gapminder_asia$country)) == length(asia_five))

# -- The empirical CDF of life expectancy (the plainest step function) ------
# One row per European country in 2007, sorted by life expectancy, with the
# share of countries at or below it.
#
# Europe's thirty rather than the world's 142, and the size is the whole point:
# a riser is 1/n of the axis, so at 142 it is 3.4 pixels, about a stroke width,
# and the staircase reads as a slightly rough line. The chapter's first `step`
# would then be a plot in which `step` and `line` are indistinguishable. At
# thirty a riser is 16.5 pixels and the treads are plain. Measured before
# choosing, by rendering both marks at both sizes.
#
# Built here rather than in the chapter because a table computed in R is a table
# only R can show: the chapter would draw it and the Python, Julia and
# JavaScript spellings of that sentence could not be written, so the page would
# lose its language tabs. Sorting and a running share are the host language's
# work in any of the four, and none of that is grammar, so the book fetches the
# answer instead of teaching one language's way to compute it.
gm_europe_cdf <- data.frame(
  life  = sort(gm_europe$life),
  share = seq_len(nrow(gm_europe)) / nrow(gm_europe)
)

# -- A policy rate, and two stock levels (the step chapter) -----------------
# Both are invented, and both are here rather than typed into the chapter for
# the same reason the gapminder cuts are: a table written inside a chunk is a
# table only R can spell, so the sentence beside it loses its Python, Julia and
# JavaScript tabs. `inventory` also used `rep()`, which the three translators
# decline as a computed column even though every value is literal.
#
# `policy_rates` holds, falls, then rises twice, which is what makes it a step
# rather than a line: the rate was never at any value between two of these.
policy_rates <- data.frame(
  year = c(2018, 2019, 2020, 2021, 2022, 2023),
  rate = c(1.50, 2.25, 0.25, 0.25, 1.75, 4.50)
)

# Two sites whose stock changes only on a delivery or a sale, so each series
# holds and jumps on its own. Eight weeks is enough for North to fall twice and
# rise once while South does something different.
inventory <- data.frame(
  week  = rep(1:8, 2),
  units = c(40, 40, 25, 25, 25, 10, 55, 55,
            30, 18, 18, 18, 42, 42, 30, 30),
  site  = rep(c("North", "South"), each = 8)
)

# -- iris (3-D scatter: three comparable measures + a category) -------------
# The textbook 3-D dataset: three flower measurements on one scale (cm) so no
# axis dwarfs another, and a species that separates cleanly in space. gapminder
# would skew a linear z — one 1.3-billion-person bar and everything else on the
# floor — which is a lesson for a later log-z, not a first 3-D plot. Renamed to
# bare, plain column names so the atoms read `x(petal_length)`, not backticks.
iris_flowers <- data.frame(
  sepal_length = iris$Sepal.Length,
  sepal_width  = iris$Sepal.Width,
  petal_length = iris$Petal.Length,
  species      = as.character(iris$Species)
)

# Built here, not in the chapter: the two species whose petals overlap, for a
# density estimated once per species (Path).
petals <- iris_flowers[iris_flowers$species != "setosa", ]
stopifnot(nrow(petals) == 100)

# A confusion matrix needs an actual class and a predicted one (Zone's tile
# plot). The "classifier" is a rule made for the example, petal length alone:
# below 2.5 cm setosa, below 4.8 versicolor, else virginica. It gets 143 of the
# 150 right: 6 versicolor read as virginica, 1 virginica as versicolor.
iris_predicted <- data.frame(
  actual    = iris_flowers$species,
  predicted = ifelse(iris_flowers$petal_length < 2.5, "setosa",
                     ifelse(iris_flowers$petal_length < 4.8, "versicolor",
                            "virginica"))
)
stopifnot(sum(iris_predicted$actual == iris_predicted$predicted) == 143)

# Each species' mean petal length and mean sepal length, each with one standard
# deviation below and above it, one row per species (Interval's whiskers in both
# directions). A summary made before the plot hands over exactly this: a center
# and two ends on each axis, so `interval * bounds(...)` draws it as it is.
.mean_sd <- function(v) round(base::mean(v) + c(0, -1, 1) * stats::sd(v), 2)
species_means <- do.call(rbind, lapply(split(iris_flowers, iris_flowers$species), function(d) {
  p <- .mean_sd(d$petal_length)
  s <- .mean_sd(d$sepal_length)
  data.frame(species = d$species[1],
             petal_length = p[1], petal_lo = p[2], petal_hi = p[3],
             sepal_length = s[1], sepal_lo = s[2], sepal_hi = s[3],
             stringsAsFactors = FALSE)
}))
rownames(species_means) <- NULL
stopifnot(nrow(species_means) == 3, all(species_means$petal_lo < species_means$petal_hi))

# Every iris measurement as a row of its own, for parallel coordinates (A third
# variable, and more): one line per flower across its four measurements, petal
# width included. All four are in centimeters, so they share an axis as they
# are; `standardized` gives each measurement a mean of 0 and a standard
# deviation of 1, the step a reader takes with their data manipulation package
# when the units differ. Rows run flower by flower, so each measurement's axis
# place is where it first appears, and no order is declared.
.measure <- c(Sepal.Length = "sepal length", Sepal.Width = "sepal width",
              Petal.Length = "petal length", Petal.Width = "petal width")
iris_measurements <- data.frame(
  flower      = rep(paste("flower", seq_len(nrow(iris))), each = 4),
  species     = rep(as.character(iris$Species), each = 4),
  measurement = rep(unname(.measure), times = nrow(iris)),
  cm          = as.vector(t(as.matrix(iris[names(.measure)])))
)
iris_measurements$standardized <- round(ave(
  iris_measurements$cm, iris_measurements$measurement,
  FUN = function(v) (v - mean(v)) / sd(v)), 3)
stopifnot(nrow(iris_measurements) == 600)
rm(.measure)

# -- A pre-computed measurement band (ribbon * bounds / dash examples) -------
# What a scoring model hands you: per raw score, an expected true score and a
# conditional SEM band around it -- already computed upstream, so the plot only
# *draws* it (gog is not the stats package). The CSEM is Lord's binomial error
# model, sqrt(x(n - x)/(n - 1)) for n = 20 items: widest at mid-scale and zero
# at both ends. The band is cut at 0 and 20, the ends of the scale, since a true
# score cannot fall outside them. (Until October 2026 a stand-in CSEM ran the
# band from -1.94 to 21.94.)
.score <- 0:20
.csem  <- sqrt(.score * (20 - .score) / 19)
score_band <- data.frame(
  score    = .score,
  expected = .score,
  lower    = pmax(.score - 1.96 * .csem, 0),
  upper    = pmin(.score + 1.96 * .csem, 20)
)
rm(.score, .csem)

# -- Medal counts (bar chart examples) --------------------------------------
medals <- data.frame(
  country = c("USA", "China", "Great Britain", "Russia", "Germany"),
  gold    = c(46.0, 38.0, 29.0, 19.0, 17.0),
  silver  = c(37.0, 31.0, 17.0, 18.0, 10.0),
  bronze  = c(38.0, 22.0, 19.0, 9.0, 15.0)
)

# -- Two cities by five-year age band (population pyramid) -------------------
# Illustrative rather than the census: two inner-city profiles with the shape
# those actually have — a spike through the twenties where people move in for
# work and study, a dip through the school years, and a long thin tail. Written
# out as literals so the book and the three parity harnesses count the same
# people.
#
# `population` is **positive here**, for both cities. The pyramid's mirror comes
# from negating one of them, and that negation is host arithmetic done in the
# chapter, where the reader can see it — the same call `cashflow` makes about a
# running total. Shipping the column pre-negated would hide the one step in the
# recipe worth explaining.
#
# `age` is a factor because a band is a name, not a number: "0" is the label of
# everyone under five, not the position 0. Alphabetical, the bands read 0, 10,
# 15, 5, which is a pyramid with its floors shuffled.
.bands <- as.character(seq(0, 85, by = 5))
census <- data.frame(
  age  = factor(rep(.bands, 2), levels = .bands),
  city = rep(c("Busan", "Seoul"), each = length(.bands)),
  population = c(
    # Busan, the smaller of the two, and the one the chapter negates
    5200, 3100, 2600, 9000, 38500, 38900, 26000, 15200, 8700,
    6800, 6300, 5800, 5100, 4200, 3400, 2200, 1300, 900,
    # Seoul
    9300, 5100, 3800, 7600, 32000, 45800, 38300, 25200, 15800,
    12800, 11000, 10900, 10400, 9100, 7500, 6400, 3900, 2600
  )
)
rm(.bands)

# The same rows, one table for each city. Two plots joined with `|` draw the
# pyramid with no negative number in either table: `reverse` runs Busan's axis
# from right to left, and each plot reads its own city's rows.
census_busan <- census[census$city == "Busan", ]
census_seoul <- census[census$city == "Seoul", ]
rownames(census_busan) <- rownames(census_seoul) <- NULL
stopifnot(nrow(census_busan) == 18, nrow(census_seoul) == 18,
          identical(census_busan$age, census_seoul$age))

# -- Multi-table example (actuals + forecast) --------------------------------
set.seed(42)
actuals <- data.frame(
  year  = 2019:2023,
  sales = c(120.0, 135.0, 128.0, 152.0, 168.0)
)
forecast <- data.frame(
  year  = 2024:2026,
  sales = c(180.0, 195.0, 210.0)
)

# The same forecast with two bands around it, for the fan chart in
# `marks/ribbon.qmd`. It starts at 2023, the last observed year, where both bands
# have no width, so the fan opens from the end of the observed line. The bands
# are those of a forecast whose standard error is 10 one year ahead and grows
# with the square root of the years ahead: 1.28 and 0.67 standard errors either
# side, the 80% and 50% bands of a normal distribution, rounded to one decimal.
.ahead <- 0:3
.mid   <- c(168.0, forecast$sales)
.se    <- 10 * sqrt(.ahead)
forecast_bands <- data.frame(
  year     = 2023:2026,
  sales    = .mid,
  lower_80 = round(.mid - qnorm(0.90) * .se, 1),
  upper_80 = round(.mid + qnorm(0.90) * .se, 1),
  lower_50 = round(.mid - qnorm(0.75) * .se, 1),
  upper_50 = round(.mid + qnorm(0.75) * .se, 1)
)
rm(.ahead, .mid, .se)

# The same bands without the 2023 row, so the fan chart's second figure can
# show the gap a forecast table leaves when it does not repeat the last
# observed year.
forecast_from_2024 <- forecast_bands[forecast_bands$year >= 2024, ]
rownames(forecast_from_2024) <- NULL

# -- Wind observations (polar examples) --------------------------------------
# The rosa ventorum is the oldest circular graphic there is, and Wilkinson's own
# example for polar coordinates (§9.1.6). Compass direction is the textbook
# variable a straight axis misreports: on a line, north-west and north-north-west
# sit at opposite ends with the whole compass between them, when they are
# neighbors. `direction` is a factor so its eight points keep compass order
# rather than alphabetical; `bearing` is the same observation in degrees, for the
# cases that want a measured angle instead of a named one.
set.seed(1443)
.compass  <- c("N", "NE", "E", "SE", "S", "SW", "W", "NW")
.n_by_dir <- c(14, 22, 41, 33, 18, 47, 63, 26)
winds <- data.frame(
  direction = factor(rep(.compass, .n_by_dir), levels = .compass),
  bearing   = rep(seq(0, 315, by = 45), .n_by_dir) + runif(sum(.n_by_dir), -22, 22),
  speed     = round(rep(c(9, 11, 14, 12, 8, 17, 21, 13), .n_by_dir) +
                      rnorm(sum(.n_by_dir), 0, 2.5), 1),
  season    = factor(sample(c("Summer", "Winter"), sum(.n_by_dir), replace = TRUE))
)
winds$bearing <- winds$bearing %% 360
rm(.compass, .n_by_dir)

# -- A month of a household's money, as links (the Sankey diagram) ----------
# One row per link: an amount moving from one place to the next, from two
# incomes into one, and on through spending groups to items and their parts.
# The groups, items and parts carry the `spending` table's own amounts, so the
# Sankey diagram and the sunburst draw one household. The branches stop at
# different depths, taxes and savings one step after the income, rent two
# steps, energy three, which is what stage columns cannot hold.
budget <- data.frame(
  source = c("Salary", "Side work", "Income", "Income", "Income", "Income",
             "Income", "Income", "Housing", "Housing", "Housing", "Utilities",
             "Utilities", "Food", "Food", "Transport", "Transport", "Car", "Car",
             "Leisure", "Leisure", "Leisure"),
  target = c("Income", "Income", "Taxes", "Housing", "Food", "Transport",
             "Leisure", "Savings", "Rent", "Utilities", "Repairs", "Energy",
             "Water", "Groceries", "Eating out", "Car", "Season ticket", "Fuel",
             "Insurance", "Holidays", "Hobbies", "Subscriptions"),
  amount = c(3400, 600, 900, 1275, 605, 315, 295, 610, 980, 175, 120, 140, 35,
             420, 185, 205, 110, 130, 75, 160, 90, 45),
  stringsAsFactors = FALSE
)
stopifnot(
  # What comes in is what goes out, at every place a link passes through.
  sum(budget$amount[budget$target == "Income"]) == sum(budget$amount[budget$source == "Income"]),
  sum(budget$amount[budget$target == "Housing"]) == sum(budget$amount[budget$source == "Housing"])
)

# -- What killed the British army in the East (Nightingale's rose) -----------
# The polar chapter opens with Florence Nightingale's 1858 diagram, so it draws
# her data rather than an imitation of it: the deaths in each month from April
# 1854 to March 1856, from three causes, as she compiled them (transcribed by
# Pearson and Short 2007, published in Friendly's HistData package as
# `Nightingale`). Her diagram draws each month's yearly death rate per 1,000
# soldiers; the chapter draws these counts, and says so. Literals rather than a dependency, since 72 counts
# are shorter than the install. Her year of the war runs April to March, which
# is where her diagram starts and why `period` cuts there, and her causes keep
# her legend's order: preventable disease, wounds, everything else.
.months <- c("Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
             "Jan", "Feb", "Mar")
.deaths <- list(
  Disease = c(1, 12, 11, 359, 828, 788, 503, 844, 1725, 2761, 2120, 1205,
              477, 508, 802, 382, 483, 189, 128, 178, 91, 42, 24, 15),
  Wounds  = c(0, 0, 0, 0, 1, 81, 132, 287, 114, 83, 42, 32,
              48, 49, 209, 134, 164, 276, 53, 33, 18, 2, 0, 0),
  Other   = c(5, 9, 6, 23, 30, 70, 128, 106, 131, 324, 361, 172,
              57, 37, 31, 33, 25, 20, 18, 32, 28, 48, 19, 35)
)
nightingale <- do.call(rbind, lapply(seq_len(24), function(i) data.frame(
  period = if (i <= 12) "1854-55" else "1855-56",
  month  = .months[(i - 1) %% 12 + 1],
  cause  = names(.deaths),
  deaths = vapply(.deaths, `[`, numeric(1), i),
  stringsAsFactors = FALSE, row.names = NULL
)))
nightingale$month <- factor(nightingale$month, levels = .months)
nightingale$cause <- factor(nightingale$cause, levels = names(.deaths))
stopifnot(
  nrow(nightingale) == 72,
  # Her totals for the two years, a check on the transcription.
  sum(nightingale$deaths[nightingale$period == "1854-55"]) == 13294,
  sum(nightingale$deaths[nightingale$period == "1855-56"]) == 4688
)
rm(.months, .deaths)

# -- One day, around the clock (periodic-axis examples) ----------------------
# Hourly readings that come back to where they started: the count at 24:00 *is*
# the count at 00:00, and both endpoints are present because both were measured.
day_cycle <- data.frame(
  hour  = 0:24,
  trips = c(31, 18, 11,  8,  9, 17, 44, 92, 141, 118, 96, 88,
            94, 90, 85, 97, 126, 158, 149, 112, 84, 66, 55, 42, 31)
)

# The same day, sampled rather than counted: a tide gauge reading every three
# hours. It reaches neither midnight, which is the ordinary case — most periodic
# data is a sample of its cycle rather than a complete turn of it. `day_cycle`'s
# two endpoints used to be the only way to close a circle, and `x(hour, limits =
# c(0, 24))` is now the general one, so this table exists to show the difference
# rather than to work around it.
tide <- data.frame(
  hour   = seq(1, 22, by = 3),
  height = c(2.1, 4.4, 3.6, 1.2, 0.9, 2.8, 4.7, 3.9)
)

# -- Six weeks of daily orders (calendar-axis examples) ----------------------
# Promoted from a scales.qmd local so the cookbook and the scales chapter read
# the same table — a second copy would drift silently (see `medals` above).
six_weeks <- data.frame(
  day    = as.Date("2024-03-01") + 0:41,
  orders = round(20 + 8 * sin(0:41 / 5) + (0:41 %% 7))
)

# -- Weekly plays by genre (the streamgraph) --------------------------------
# Four series over half a year, each rising and falling at a different time.
# That last property is the whole reason this table exists rather than one of
# the others: a stacked area is hardest to read when the bands take turns, since
# every band above the floor then carries the movement of the ones below it as
# well as its own, and `stack(baseline = "wiggle")` is the layout that answers
# exactly that. `gm_all`'s populations only ever grow, so all three baselines
# draw nearly the same picture there and would demonstrate nothing.
#
# Deterministic: a fixed seed, and the noise is small next to the humps, so the
# shape a reader sees is the formula's rather than one draw's.
set.seed(7)
.weeks <- 1:26
.hump <- function(peak, height) {
  round(pmax(2, height * exp(-((.weeks - peak)^2) / 60) + 6 + rnorm(26, 0, 1.2)), 1)
}
listening <- data.frame(
  week  = rep(.weeks, 4),
  genre = factor(rep(c("Folk", "Jazz", "Techno", "Ambient"), each = 26),
                 levels = c("Folk", "Jazz", "Techno", "Ambient")),
  plays = c(.hump(4, 34), .hump(11, 26), .hump(18, 40), .hump(23, 22))
)
rm(.weeks, .hump)

# Two *categorical* readings of the same date, for the calendar heatmap — the
# tile plot's plainest case, where the cells are a grid someone already lives by.
# Derived here rather than in the chapter so the chunk shows the grammar and not
# a paragraph of date arithmetic; the arithmetic is the host's job either way,
# which is the same division `x(sin(t))` is refused under.
#
# Both are **factors**, because both have an order that is not alphabetical and
# is not the order they happen to appear in. Monday..Sunday is the whole point of
# a calendar's rows, and "Week 2" sorts before "Week 10" only if you say so.
.wd <- format(six_weeks$day, "%a")
six_weeks$weekday <- factor(.wd, levels = c("Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"))
.wk <- paste("Week", (as.integer(six_weeks$day - min(six_weeks$day)) %/% 7) + 1)
six_weeks$week <- factor(.wk, levels = unique(.wk))
rm(.wd, .wk)
stopifnot(nlevels(six_weeks$weekday) == 7, nlevels(six_weeks$week) == 6)

# -- Thresholds to draw a `rule` at -----------------------------------------
# A rule's position is a *column*, never a bare number, which is the rule every
# atom that takes a column keeps. What it buys is here: one table draws three
# reference lines at once, and a second column colors them.
#
# Each frame holds **one** of the plot's position columns and nothing else, and
# that is not tidiness — it is how a rule knows which axis it sits on. Handed a
# table with both, the grammar has nothing to read the orientation off and
# refuses (see the Rule chapter's last section).
life_bands <- data.frame(
  life = c(60.0, 70.0, 80.0),
  band = c("Low", "Middle", "High")
)

# A rug needs no table of its own: it is a `rule` layer on the scatter's table
# with one position named on the layer, `rule + x(gdp)`, so the two single-column
# frames that once carried it (`gdp_rug`, `life_rug`) are gone.

# -- A note to write on a plot (per-layer position examples) ------------------
# Deliberately spelled in its own vocabulary: `at`/`value` where the base table
# says `gdp`/`life`. That is the whole point of the example — the note is on the
# same two axes, in the same units, and differs only in what its columns are
# called, which is what a second table nearly always looks like when you did not
# write it yourself.
#
# The notes say what the cloud of points does at each income, in plain words: a
# plot's text stays English in every edition, so no translator can repair a
# figure of speech in it. They read "income takes off" and "the long plateau"
# until October 2026, and the first was also wrong, since $10,000 is where the
# steep rise ends rather than where it starts. Both
# describe the slope, the one thing the plot shows at that income.
milestones <- data.frame(
  at    = c(10000.0, 40000.0),
  value = c(72.0, 80.0),
  note  = c("less steep from here", "almost flat here")
)

# A target to ring the wind rose with (polar examples). One column, `speed`,
# which is the *radial* axis there — so the rule spans the turn and closes.
speed_target <- data.frame(speed = 15.0)

# -- Zones to shade (rectangle / highlight examples) -------------------------
# A zone's sides are *columns*, so one row is one rectangle and one table draws
# several — the same property that lets one `rule` table draw several lines.
#
# `recessions` bounds only the **domain** axis, so the zones span the panel's
# full height however the measure axis is scaled. That is what a `ribbon` cannot
# do: it would have to be told a top and a bottom, and any number you pick either
# falls short of the panel or widens the axis to reach it.
quarterly <- data.frame(
  year  = 2005:2023,
  sales = c(95, 104, 118, 112, 88, 97, 110, 121, 133,
            140, 152, 160, 171, 178, 186, 131, 141, 168, 190)
)
recessions <- data.frame(
  start = c(2007.9, 2020.0),
  end   = c(2009.5, 2020.9),
  slump = c("Financial crisis", "Pandemic")
)

# The measure pair on its own: a target corridor spanning the full width.
target_band <- data.frame(lower = 150.0, upper = 175.0)

# -- A rectangle that is the data, not the highlight (finance examples) ------
# The tables above shade a region *behind* a plot. These two are the other
# reading of the same mark: the rectangle is the measurement, and there is
# nothing underneath it.
#
# `cashflow` carries only the **changes**, never the running total. The
# Channels and Nest chapters draw it; the Bar chapter's waterfall is drawn from
# `income` below, the form most finance readers know.
#
# The step is a factor so the axis keeps the order the money moved in.
cashflow <- data.frame(
  step  = factor(c("Opening", "Sales", "Refunds", "Costs", "Tax", "Closing"),
                 levels = c("Opening", "Sales", "Refunds", "Costs", "Tax", "Closing")),
  delta = c(120.0, 45.0, -18.0, -32.0, -14.0, 0.0)
)

# The Bar chapter's waterfall: an illustrative income statement, as tidy data. One
# row per item and each item's own `amount`, a cost negative. Nothing in it is
# computed for the plot: `bar * cumulative(start_from = "previous")` adds the items
# up in their order and stands each bar on the total before it, so gross profit,
# operating income and net income are the running total after the cost of goods,
# the operating costs and the tax. The items are a factor so the axis keeps the
# statement's order.
.items <- c("Revenue", "Cost of goods", "Operating costs", "Interest",
            "Other income", "Tax")
income <- data.frame(
  item   = factor(.items, levels = .items),
  amount = c(500.0, -290.0, -130.0, -10.0, 15.0, -20.0)
)

# Fourteen trading sessions, open/high/low/close. Illustrative rather than
# logged — a random walk with the four numbers in the relation they always hold
# (`low` <= min(open, close), `high` >= max) — but written out as literals so the
# book and the three parity harnesses draw the same fourteen candles.
#
# The session is a factor for the reason the step is: a categorical axis puts the
# sessions at even spacing, which is what a trader's chart does with the weekend.
# `day` is each session's date, the fourteen weekdays from Monday, March 2, 2026,
# so the Zone chapter can draw the same candles on the calendar (`x(day)`), with
# the two weekends left empty. Weekdays by ISO number, so no locale decides them.
.trading <- seq(as.Date("2026-03-02"), by = "day", length.out = 20)
sessions <- data.frame(
  session = factor(sprintf("%02d", 1:14), levels = sprintf("%02d", 1:14)),
  day   = .trading[!format(.trading, "%u") %in% c("6", "7")][1:14],
  open  = c(100.39, 99.41, 101.02, 102.09, 105.03, 106.28, 103.97,
            103.59, 107.00, 110.20, 111.22, 111.25, 111.94, 111.85),
  close = c(100.45, 99.72, 103.11, 102.01, 104.85, 105.77, 106.74,
            103.88, 109.35, 112.52, 112.28, 110.74, 114.20, 113.49),
  high  = c(100.66, 99.93, 104.19, 102.98, 105.71, 106.36, 107.77,
            104.98, 109.62, 113.27, 112.37, 111.86, 115.16, 114.66),
  low   = c(99.98, 98.66, 100.53, 101.60, 103.86, 104.94, 103.58,
            103.06, 106.68, 110.04, 110.12, 109.89, 111.25, 110.75)
)

# -- A household budget, as a tree (sunburst / icicle examples) --------------
# Every other table here is flat: one row is one observation, and each column
# says something about that row. This one is a **tree** flattened into a table,
# because a table is the only shape gog has for one. A row is a leaf, something
# money was actually spent on, and its first three columns are the path from the
# root down to it, so `Housing / Utilities / Energy` and `Housing / Rent` are
# branches of different lengths off the same trunk.
#
# `detail` is NA where a branch stops at the second level, and that is the
# ordinary case rather than a gap in the data: rent has no sub-parts worth
# naming. The chapter reads it as "no third ring here" and leaves the outer ring
# blank across those wedges, which is what gives a real sunburst its ragged rim.
#
# **Only the leaves carry an amount.** Every interior total is the sum of the
# leaves below it, computed in the chapter, because a table carrying both would
# hold two sources of truth for one number with nothing to say which won.
#
# Row order is drawing order. gog reads no meaning into a tree, having none, so
# the sweep round the circle is the order the rows arrive in: grouped by branch,
# and largest first inside each branch, which is the arrangement that puts the
# big wedges together instead of scattering them round the dial. Sorting the
# table differently redraws the plot, and nothing warns you, because to the
# engine these are twelve unrelated rows.
spending <- data.frame(
  group  = c(rep("Housing", 4), rep("Food", 2), rep("Transport", 3),
             rep("Leisure", 3)),
  item   = c("Rent", "Utilities", "Utilities", "Repairs",
             "Groceries", "Eating out",
             "Car", "Car", "Season ticket",
             "Holidays", "Hobbies", "Subscriptions"),
  detail = c(NA, "Energy", "Water", NA,
             NA, NA,
             "Fuel", "Insurance", NA,
             NA, NA, NA),
  amount = c(980, 140, 35, 120,
             420, 185,
             130, 75, 110,
             160, 90, 45)
)

# -- How four cities get to work (the mosaic) --------------------------------
# Two categories and a count, which is the shape a mosaic is read from: `city`
# divides the width in proportion to how many people were surveyed there, and
# `mode` divides each of those columns by how that city splits.
#
# The sample sizes are deliberately uneven — 500 in Millbrook against 1,540 in
# Ashford — because that is the whole reason a mosaic exists rather than four
# stacked bars side by side. Equal-width bars would show the four splits and say
# nothing about how much each one is worth knowing; here the narrow column is
# narrow, and a reader can see at a glance that Millbrook's striking cycling
# share rests on a third of Ashford's evidence.
#
# The smallest column is still wide enough to hold its own name, which is not a
# detail: the chapter labels the columns with a `text` layer, and a label wider
# than the column it names is the plot arguing with itself.
#
# One row per cell, and every count on a leaf: an interior total would be a
# second source of truth for a number the partition already computes.
commutes <- data.frame(
  city = rep(c("Ashford", "Brightwell", "Calder", "Millbrook"), each = 4),
  mode = rep(c("Car", "Bus or tram", "Bicycle", "On foot"), 4),
  people = c(
    980, 340, 110, 110,   # Ashford — a big, car-shaped city
    420, 380, 130,  70,   # Brightwell — buses carry nearly as many as cars
    260, 120, 240, 130,   # Calder
    120,  60, 210, 110    # Millbrook — small, and mostly on two wheels
  )
)

# -- Two gliders circling up one thermal (3-D route examples) ----------------
# A `path` in `space` is a *route*, and the reading order is the table's order,
# which here is time. Illustrative rather than logged: two gliders share a
# thermal half a turn apart and climb at slightly different rates, so the coils
# thread through each other instead of sitting side by side. That is the case a
# depth sort has to get right, and the case a per-stroke sort gets wrong.
.turns <- seq(0, 3.25 * 2 * pi, length.out = 170)
thermals <- rbind(
  # The wide one, circling the edge of the lift and climbing slowly.
  data.frame(
    east     = 330 * cos(.turns),
    north    = 330 * sin(.turns),
    altitude = 900 + .turns * 58,
    glider   = "Alpha"
  ),
  # The tight one, centered better on the core: a smaller circle, a faster climb.
  # Different radii as well as different phases, so the two coils genuinely pass
  # in front of and behind each other rather than sitting in parallel rings.
  data.frame(
    east     = 165 * cos(.turns + pi),
    north    = 165 * sin(.turns + pi),
    altitude = 900 + .turns * 79,
    glider   = "Bravo"
  )
)
# When the samples were taken, so the route can also be *flown* rather than only
# traced. `path` reads the table's order and draws the whole flight at once;
# `play(second)` advances through the same order and draws where the glider is.
# One column, two readings, which is the pair the play chapter is built on.
thermals$second <- rep(seq(0, by = 2, length.out = length(.turns)), 2)
rm(.turns)

# Built here, not in the chapter: the same flight with `second` also kept as a
# label, so a facet can draw one panel per moment (Play).
thermal_moments <- thermals
thermal_moments$moment <- factor(thermal_moments$second)

# The marker that climbs the route above, sampled every 20 seconds so a sequence
# is 17 frames rather than 170.
#
# **Its time column is called `instant`, not `second`, and that is not tidiness.**
# The engine builds the frame list from *every source table carrying the played
# column*, not only from the layer that bound `play` — one plot, one sequence, on
# the same rule that gives it one scale. So naming this column `second` too would
# hand the backdrop's 170 distinct seconds to the sequence and draw 170 frames
# instead of 17. `milestones` above makes the same argument for a different
# reason; this is where it has teeth.
thermal_marks <- thermals[thermals$second %% 20 == 0, c("east", "north", "altitude", "glider")]
thermal_marks$instant <- thermals$second[thermals$second %% 20 == 0]

# -- One ripple tank, two depths (the cube, the panels and the frames at once) --
# The only four-dimensional table in this file: a height over a floor, in two
# tanks, at twelve instants. It exists because the three things the book teaches
# last — the third position, the panels and the frames — have no shared example
# otherwise, and a sentence spending all three at once is worth being able to
# write.
#
# Illustrative rather than measured, like `thermals` and `winds`, but *computed*
# rather than sampled, so there is no `set.seed` here: every number is a value of
# one formula and the same formula draws the same tank every time.
#
# A dipper taps one corner of each tank at one fixed rate, and the arc it makes
# travels outward at the water's own speed. The tanks differ only in depth, and
# depth is what sets that speed: from identical tapping, the shallow tank's
# crests sit 140 mm apart and the deep tank's 220 mm. So the facet compares two
# wavelengths against one shared height scale, and what moves is the arcs leaving
# the corner.
#
# **One shared period is what closes the loop.** Both tanks are driven at the same
# rate, so twelve instants cover exactly one tap in either, and the twelfth frame
# is one step before the first repeats. Tanks with different *periods* would need
# a common multiple of frames before the sequence came back to where it started,
# and the seam would show on every loop.
#
# **Three things keep the sheet from spiking where the dipper is**, and each is a
# way of not dividing by a radius:
#   1. The envelope is 1 / (1 + (r/260)^2), which is finite at r = 0. Real
#      cylindrical spreading falls off as 1/sqrt(r), is infinite at the source,
#      and draws as one node shot through the lid of the cube.
#   2. The dipper sits at a *half-cell offset*, so no node lands on it. The nodes
#      nearest it are then all the same distance away and so all the same height,
#      where a node exactly on it would stand alone.
#   3. The wavelength is at least *six node spacings*. At six, neighboring nodes
#      are 60 degrees apart in phase and swing the full amplitude between them;
#      below six the mesh aliases and the sheet reads as noise rather than as a
#      wave. 140 mm at 20 mm spacing is seven, and 220 mm is eleven.
#
# The corner rather than the middle, for reach: centered, the radius spans seven
# node spacings and the tank holds one and a half wavelengths. From the corner it
# spans twenty, so the shallow tank shows 2.8 arcs against the deep tank's 1.8, at
# the same size and the same cost.
#
# 15 x 15 nodes at 12 instants is 5,400 rows and 4,704 faces, about 700 KB of SVG.
# Sixteen instants is 960 KB for a picture that reads the same, and one `<path>`
# per face is a cost `maunga_whau` already asks to be considerate with — here paid
# once per frame per panel.
.node  <- seq_len(15) * 20                       # mm across the tank floor
.floor <- expand.grid(across = .node, along = .node)
.r     <- sqrt((.floor$across - 10)^2 + (.floor$along - 10)^2)
.tank  <- function(name, wavelength) do.call(rbind, lapply(1:12, function(i)
  data.frame(
    across  = .floor$across,
    along   = .floor$along,
    height  = round(6 / (1 + (.r / 260)^2) *
                      sin(2 * pi * (.r / wavelength - (i - 1) / 12)), 3),
    tank    = name,
    instant = i
  )))
ripples <- rbind(.tank("Shallow", 140), .tank("Deep", 220))
# Shallow first: the reading runs from the busier sheet to the calmer one, where
# alphabetically it would be "Deep". A factor is how a table says so (`census`).
ripples$tank <- factor(ripples$tank, levels = c("Shallow", "Deep"))
stopifnot(
  nrow(ripples) == 15 * 15 * 12 * 2,
  # A complete grid per (tank, instant), which is what a `surface` needs: a face
  # spans four nodes, and a missing node opens a hole in the sheet.
  all(table(ripples$tank, ripples$instant) == 225),
  # Nothing sits on the dipper, so nothing divides by zero and nothing stands alone.
  min(.r) > 0
)
rm(.node, .floor, .r, .tank)

# A `surface` needs one row per (x, y) crossing, and the canonical grid in R is
# `volcano` — Maunga Whau (Mt Eden), digitized from a topographic map by Ross
# Ihaka and shipped with base R, so this table needs no dependency.
#
# The help page settles which index is which, and it is worth getting right rather
# than guessing: "rows corresponding to grid lines running east to west and
# columns to grid lines running south to north." A row is therefore a line of
# constant *northing*, so the row index is north and the column index is east.
#
# Kept as every second grid line, which is a 20 m spacing rather than the source's
# 10 m: 44 x 31 nodes is 1290 faces, where the whole matrix would be 5160. The
# terrain still reads at this spacing, and a mark that emits one `<path>` per face
# is worth being considerate with. `expand.grid` is deliberately *not* used — it
# varies its first argument fastest and `as.vector` varies the matrix's row index
# fastest, so pairing the two silently transposes the map.
.v <- datasets::volcano[seq(1, nrow(datasets::volcano), by = 2),
                        seq(1, ncol(datasets::volcano), by = 2)]
maunga_whau <- data.frame(
  east      = rep(seq_len(ncol(.v)) * 20, each = nrow(.v)),
  north     = rep(seq_len(nrow(.v)) * 20, times = ncol(.v)),
  elevation = as.vector(.v)
)
rm(.v)

# -- Maunga Whau reshaped, and a bowl sampled twice (Surface) ----------------
# Built here, not in the chapter. `peak` leaves out a block of nodes, so the
# sheet is drawn with a gap left open. `band` names two halves of the floor, so
# `color()` paints the faces of one sheet two colors; it does not split the sheet
# (only `group` does). "Halves" rather than "slopes": the chapter's slope is how
# steep a face is, and the summit and the crater both lie in the south half.
# `relief` adds how steep the ground is at each node:
# the rise to the next node north and to the next node east, combined.
peak <- maunga_whau[!(maunga_whau$east > 300 & maunga_whau$east < 440 &
                        maunga_whau$north > 400 & maunga_whau$north < 560), ]
band <- maunga_whau
band$side <- ifelse(band$north > 440, "north half", "south half")
relief <- maunga_whau
.h    <- matrix(relief$elevation, nrow = length(unique(relief$north)))
.up   <- rbind(.h[-1, ], .h[nrow(.h), ])
.side <- cbind(.h[, -1], .h[, ncol(.h)])
relief$steepness <- as.vector(sqrt((.up - .h)^2 + (.side - .h)^2))
rm(.h, .up, .side)

# One smooth bowl sampled on a 3 by 3 grid and on a 7 by 7 grid, so the chapter
# can show that a surface has as many faces as its grid has cells.
.bowl <- function(n) {
  g <- expand.grid(a = seq(-2, 2, length.out = n), b = seq(-2, 2, length.out = n))
  g$v <- 0.019 + 0.0025 * (g$a^2 + g$b^2)
  g
}
coarse <- .bowl(3)
fine   <- .bowl(7)
rm(.bowl)

# -- Gradient descent in a narrow valley (the floor of the cube, Space) -------
# A loss over two weights, 0.5 w1^2 + 5 w2^2: a long valley along `w1`, ten times
# steeper across it along `w2`. `descent_surface` measures it on a grid, so
# `surface` draws it and `contour` traces its lines; `descent_steps` is gradient
# descent from (-2.8, 1.2) at a learning rate of 0.18, one row per step. Each
# step goes straight downhill, which in this valley is mostly across it, so the
# steps cross the valley at every step while they move along it. Computed here,
# no randomness.
.loss <- function(w1, w2) 0.5 * w1^2 + 5 * w2^2
descent_surface <- expand.grid(w1 = seq(-3, 3, by = 0.15), w2 = seq(-1.5, 1.5, by = 0.075))
descent_surface$loss <- round(.loss(descent_surface$w1, descent_surface$w2), 4)
.w <- c(-2.8, 1.2)
descent_steps <- do.call(rbind, lapply(0:30, function(i) {
  row <- data.frame(step = i, w1 = round(.w[1], 4), w2 = round(.w[2], 4),
                    loss = round(.loss(.w[1], .w[2]), 4))
  .w <<- .w - 0.18 * c(.w[1], 10 * .w[2])
  row
}))
rm(.loss, .w)

# -- Where the earthquakes are, under Fiji (a cube of real measurement) -------
# `datasets::quakes`: 1,000 events recorded near Fiji, each with a position on
# the globe and a depth below it. Base R again, so no dependency, and it is the
# counterweight the 3-D chapters need — `ripples` is a formula and `thermals` is
# an illustration, where every number here was measured.
#
# The shape is the point. These are not scattered through the volume: they lie on
# a sheet that dives away from the trench, which is the Tonga-Kermadec slab going
# down under the Australian plate. It is a structure a reader can *see* in the
# cube and cannot see in any pair of the three columns, which is the argument for
# the third position made by data rather than by prose.
#
# `elevation` rather than `depth`, negated, for the same reason `maunga_whau`
# uses that word: `z` runs up, so a number that means "below sea level" has to be
# negative or the slab is drawn upside down. The vocabulary is shared with the
# volcano deliberately — one word for height above the datum, whichever side of
# it the measurement falls.
quakes_fiji <- data.frame(
  east      = datasets::quakes$long,
  north     = datasets::quakes$lat,
  elevation = -datasets::quakes$depth,
  magnitude = datasets::quakes$mag
)
# Depth in the three classes seismology uses (ruled 2026-12-06): shallow to
# 70 km, intermediate to 300 km, deep to 700 km. It replaced eight 90 km bands
# named `slab`, whose edges meant nothing in the field, and whose name does: a
# slab is the sheet of ocean floor sinking into the earth, the sheet the cube
# draws. Three groups also give the faceted globes room to be read. This is what
# `play` advances through in the cookbook, to make one point: the frames run
# along *any* ordered column, and this one is not time. A factor fixes the order,
# because the labels are text and text otherwise runs alphabetically.
quakes_fiji$depth_class <- cut(
  datasets::quakes$depth, breaks = c(0, 70, 300, 700), include.lowest = TRUE,
  labels = c("shallow, 0-70 km", "intermediate, 70-300 km", "deep, 300-700 km")
)
stopifnot(
  nrow(quakes_fiji) == 1000,
  # Every event lands in a class: the deepest is 680 km, so 700 covers them all.
  !anyNA(quakes_fiji$depth_class)
)

# -- What eight pantry staples are made of (the cluster tree) ----------------
# One row is one (food, nutrient) pair, the long form a tile plot reads
# directly and `cluster` profiles over. Literal values, roughly per 100 g as
# commonly served, chosen so the tree finds groups a reader already believes:
# the two grains, the two legumes, the two animal proteins, and almonds off on
# their own where the fat column puts them. Nothing is standardized — that the
# large columns weigh most is part of what the chapter teaches.
#
# The arrival order interleaves those groups on purpose. The chapter's first
# tile plot draws the slots in arrival order to show an order nothing chose,
# and an arrival order that already grouped the foods would show no such
# thing — the un-clustered picture must have a visible problem for the
# clustered one to fix.
nutrients <- local({
  foods <- c("salmon", "rice", "almonds", "lentils",
             "chicken", "spinach", "beans", "oats")
  kinds <- c("protein", "fat", "carbs", "fiber", "iron")
  amounts <- c(
    25.4, 12.4,  0.0,  0.0, 0.5,   # salmon
     2.7,  0.3, 23.0,  1.8, 0.5,   # rice
    21.2, 49.9, 21.6, 12.5, 3.7,   # almonds
     9.0,  0.4, 20.0,  7.9, 3.3,   # lentils
    31.0,  3.6,  0.0,  0.0, 1.0,   # chicken
     2.9,  0.4,  3.6,  2.2, 2.7,   # spinach
     8.9,  0.5, 23.7,  8.7, 2.1,   # beans
     2.5,  1.5, 18.0,  1.7, 0.9    # oats
  )
  data.frame(
    food     = rep(foods, each = length(kinds)),
    nutrient = rep(kinds, times = length(foods)),
    amount   = amounts
  )
})

# The same amounts as standard scores (Cluster): each nutrient's mean subtracted
# and the result divided by its standard deviation, so a row of the clustered
# heatmap compares the foods within one nutrient whatever its unit. Two decimals,
# which move no join of either tree.
nutrient_scores <- data.frame(
  food     = nutrients$food,
  nutrient = nutrients$nutrient,
  score    = round(ave(nutrients$amount, nutrients$nutrient,
                       FUN = function(v) (v - base::mean(v)) / stats::sd(v)), 2)
)
stopifnot(all(abs(tapply(nutrient_scores$score, nutrient_scores$nutrient, base::mean)) < 0.01))

# What kind of food each one is, one row per food, for the strip of colors above
# the clustered heatmap (Cluster).
food_groups <- data.frame(
  food  = unique(nutrients$food),
  group = c("meat and fish", "grain", "nut", "bean",
            "meat and fish", "vegetable", "bean", "grain")
)

# ---------------------------------------------------------------------------
# Write every frame to book/data/*.csv
#
# A double is written at the shortest precision that still parses back to the
# same value, rather than at a flat 17 significant digits. Flat 17 renders 5.1
# as 5.0999999999999996 and costs the format the readability and the clean
# diffs that chose CSV in the first place.
#
# 31 of 35 frames round-trip bit-exactly. The other four carry values from
# `runif`/`rnorm` where R's own decimal parsing does not recover the last bit at
# any precision — measured: %.17g through %.21g all fail, and more digits made
# it worse. That was chased far enough to establish it does not matter: the two
# worst frames, `winds` (25 values) and `thermals` (134), render **byte-
# identical** SVG from the CSV, because a coordinate is printed to two decimals
# and a one-ULP difference cannot reach it. The standard here is the plot, not
# the decimal.
# ---------------------------------------------------------------------------

.gog_shortest <- function(v) {
  vapply(v, function(x) {
    if (is.na(x)) return(NA_character_)
    s <- NULL
    for (d in 15:17) {
      cand <- format(x, digits = d, trim = TRUE, scientific = FALSE)
      if (identical(as.numeric(cand), x)) { s <- cand; break }
    }
    if (is.null(s)) s <- format(x, digits = 17, trim = TRUE, scientific = FALSE)
    # A whole double keeps its point. Without this `120.0` writes as "120" and
    # every CSV reader in every language infers an integer column, so a double
    # silently becomes an int on the way back — 21 of the 35 frames changed type
    # that way before this line existed. The point is the column's type,
    # written down where the file can carry it, and it costs one character.
    if (!grepl("[.eE]", s)) s <- paste0(s, ".0")
    s
  }, character(1), USE.NAMES = FALSE)
}

.gog_as_csv <- function(x) {
  if (is.factor(x))                   return(as.character(x))
  if (inherits(x, "Date"))            return(format(x, "%Y-%m-%d"))
  # A time, before the `is.double()` test below, which would otherwise catch it:
  # POSIXct *is* a double underneath, so the epoch seconds would be written and
  # the column would read back as a plain number on a linear axis. Written in
  # UTC because that is the zone it was built in, and `data.R` reads it back the
  # same way; a zone left to the reader's machine is a plot that moves.
  if (inherits(x, "POSIXct"))         return(format(x, "%Y-%m-%d %H:%M:%S", tz = "UTC"))
  if (is.integer(x) || is.logical(x)) return(as.character(x))
  if (is.double(x))                   return(.gog_shortest(x))
  as.character(x)
}

# ---------------------------------------------------------------------------
# The chapters' own small tables
#
# Every one of these was typed into a chunk in the chapter that draws it. They
# are here instead for one reason: a table written inside a chunk is a table
# only R can spell, so the sentence beside it loses its Python, Julia and
# JavaScript tabs, and a reader of those three sees a page the R reader does
# not. The chapters now read them like any other shared table, and show them
# with `peek()`.
#
# A few definitions deliberately stayed in their chapters, because there the
# typing is the lesson rather than the setup: the Data chapter's declared order,
# missing values and non-ASCII names; the Bar chapter's duplicate categories;
# and the Polar chapter's refused `NA` parent. The Zone chapter's funnel was one
# of them until October 2026; it is `sales_funnel` below, now the Bar chapter's.
#
# A dot-prefixed name is an intermediate: `ls()` skips it, so it is used here
# and never written out as a table of its own.
# ---------------------------------------------------------------------------

.gog_data_dir <- local({
  for (up in c(".", "..", "../..", "../../..")) {
    if (dir.exists(file.path(up, "gog-cli")))
      return(normalizePath(file.path(up, "book", "data"), mustWork = TRUE))
  }
  stop("make-data.R: cannot find the repository root from ", getwd())
})
# `world_borders` is not built here — it is Natural Earth's outline, which
# `fetch-data.R` downloads and simplifies — so the tables derived from it read
# the CSV back.
.world <- read.csv(file.path(.gog_data_dir, "world_borders.csv"),
                   stringsAsFactors = FALSE)

# -- Life expectancy joined to the outlines (Map) ---------------------------
# Built here, not in the chapter. The outline is read as `data.R` reads it, so
# the joined rows are the rows the chapter drew. A country is kept only when its
# name is spelled the same way in both tables, which is the point Map makes.
.borders <- read.csv(file.path(.gog_data_dir, "world_borders.csv"),
                     stringsAsFactors = FALSE, na.strings = "",
                     colClasses = c(country = "character", continent = "character",
                                    piece = "character"))
filled <- .borders
filled$life <- gapminder_2007$life[match(filled$country, gapminder_2007$country)]
filled <- filled[!is.na(filled$life), ]

# Each year joined to its own copy of the outline; `era` says which copy is which.
.e57 <- gm_eras[gm_eras$era == "1957", ]
.e07 <- gm_eras[gm_eras$era == "2007", ]
.then <- .borders
.then$era <- "1957"
.then$life <- .e57$life[match(.then$country, .e57$country)]
.now <- .borders
.now$era <- "2007"
.now$life <- .e07$life[match(.now$country, .e07$country)]
eras <- rbind(.then, .now)
eras <- eras[!is.na(eras$life), ]
rm(.e57, .e07, .then, .now)

# Lesotho, and South Africa around it, each with its 2007 life expectancy.
enclave <- .borders[.borders$country %in% c("South Africa", "Lesotho"), ]
enclave$life <- gapminder_2007$life[match(enclave$country, gapminder_2007$country)]

# Greenland and the countries of Africa, the two regions Map compares by area.
# `region` says which of the two a vertex belongs to, and gives the legend its names.
greenland_africa <- .borders[.borders$country %in% "Greenland" |
                               .borders$continent %in% "Africa",
                             c("lon", "lat", "country", "piece")]
greenland_africa$region <- ifelse(greenland_africa$country == "Greenland",
                                  "Greenland", "Africa")
# -- South America as a GeoJSON file (Map, "Boundaries from a file") ----------
# The one file here that is not a table: the shape a boundary file has before
# `data()` reads it, one feature for each country, so the chapter can read a real
# file in all four languages. Built from `world_borders`, so its outlines are the
# ones every other map in the book draws. A country of one piece is a Polygon and
# one of several (Argentina and Chile, with Tierra del Fuego) a MultiPolygon; none
# here has a hole. `life` is gapminder_2007's, and null for the three countries
# gapminder does not list. One feature on each line, so a diff reads.
.sa <- .borders[.borders$continent == "South America", ]
.sa_feature <- function(country) {
  rows <- .sa[.sa$country == country, ]
  rings <- lapply(split(rows, factor(rows$piece, levels = unique(rows$piece))), function(r)
    unname(Map(function(lon, lat) c(lon, lat), r$lon, r$lat)))
  geometry <- if (length(rings) == 1L) {
    list(type = "Polygon", coordinates = list(rings[[1L]]))
  } else {
    list(type = "MultiPolygon", coordinates = unname(lapply(rings, list)))
  }
  life <- gapminder_2007$life[match(country, gapminder_2007$country)]
  jsonlite::toJSON(list(type = "Feature",
                        properties = list(country = country,
                                          life = if (is.na(life)) NULL else life),
                        geometry = geometry),
                   auto_unbox = TRUE, digits = NA, null = "null")
}
.sa_text <- paste0('{"type": "FeatureCollection", "features": [\n',
                   paste(vapply(unique(.sa$country), .sa_feature, character(1)),
                         collapse = ",\n"),
                   "\n]}\n")
.sa_path <- file.path(.gog_data_dir, "south_america.geojson")
if (!file.exists(.sa_path) || !identical(readChar(.sa_path, file.size(.sa_path), useBytes = TRUE), .sa_text)) {
  writeLines(.sa_text, .sa_path, sep = "")
  cat("wrote south_america.geojson\n")
}
rm(.sa, .sa_feature, .sa_text, .sa_path)

rm(.borders)

# -- Channels: two series told apart twice over ------------------------------
channel_sales <- data.frame(
  quarter = rep(c("Q1", "Q2", "Q3"), each = 2),
  channel = rep(c("Retail", "Online"), 3),
  revenue = c(4, 3, 5, 6, 4, 8)
)

team_trend <- data.frame(
  month = rep(1:6, 2),
  team  = rep(c("North", "South"), each = 6),
  sales = c(2, 3, 4, 5, 6, 7,  5, 4, 4, 3, 2, 2)
)

# -- Faceting: one world-wide line drawn into every panel --------------------
# One row and one column: a `rule` takes its axis from the only position its
# table holds, so the median needs no gdp beside it to be drawn across a panel.
world_median <- data.frame(life = round(median(gapminder_2007$life), 1))

# -- Globe and map -----------------------------------------------------------
flight <- data.frame(lon = c(139.69, -118.24), lat = c(35.69, 34.05))

cities <- data.frame(
  city = c("Seoul", "Tokyo", "Singapore", "Delhi", "Cairo",
           "London", "Anchorage", "Sydney"),
  lon  = c(126.98, 139.69, 103.82, 77.21, 31.24, -0.13, -149.90, 151.21),
  lat  = c(37.57, 35.68, 1.35, 28.61, 30.04, 51.51, 61.22, -33.87)
)
.legs <- data.frame(
  route = rep(c("Seoul-Tokyo", "Seoul-Singapore", "Seoul-Delhi",
                "Delhi-Cairo", "Cairo-London", "Tokyo-Anchorage",
                "Singapore-Sydney"), each = 2),
  city  = c("Seoul", "Tokyo", "Seoul", "Singapore", "Seoul", "Delhi",
            "Delhi", "Cairo", "Cairo", "London", "Tokyo", "Anchorage",
            "Singapore", "Sydney")
)
routes <- merge(.legs, cities, by = "city", sort = FALSE)

# One row, read by both the globe chapter and the map chapter, which draw the
# same line on a sphere and on a flat page.
equator <- data.frame(lat = 0)

# Two rows for the globe chapter, drawn beside the equator: a meridian runs only
# from pole to pole, so a circle through both poles is two of them, longitude
# zero (through Greenwich) and 180 degrees on the other side of the earth.
meridian_circle <- data.frame(lon = c(0, 180))

# Five meridians, 60 degrees apart, for the map chapter: under Equal Earth all but
# the central one bend toward the poles.
meridians <- data.frame(lon = c(-120, -60, 0, 60, 120))

capitals <- data.frame(
  lon  = c(-0.13, 139.69, -77.04, 149.13, 18.42),
  lat  = c(51.51,  35.69,  38.91, -35.28, -33.92),
  name = c("London", "Tokyo", "Washington", "Canberra", "Cape Town"))

far_north <- data.frame(
  lon = c(0, 15, -45, 10),
  lat = c(60, 78, 83, 89))

.centers <- do.call(rbind, lapply(split(.world[, c("lon", "lat")],
                                        .world$country), colMeans))
population_spikes <- data.frame(country = rownames(.centers), .centers)
.matched <- match(population_spikes$country, gapminder_2007$country)
population_spikes$people <- gapminder_2007$population[.matched]
population_spikes$continent <- gapminder_2007$continent[.matched]
population_spikes <- population_spikes[!is.na(population_spikes$people), ]

# -- Marks -------------------------------------------------------------------
# Long department names, which is the argument for putting a category on y.
departments <- data.frame(
  department = c("Research & Development", "Sales and Marketing",
                 "Customer Operations", "Finance", "People & Culture"),
  headcount  = c(128.0, 96.0, 74.0, 31.0, 22.0)
)

# Five teams, thirty people each. Drawn rather than measured, which is why the
# seed is here: the box chapter's plot has to be the same on every render.
set.seed(4)
.teams <- c("Research & Development", "Sales & Marketing",
            "Customer Operations", "Finance", "People & Culture")
tenure <- data.frame(
  team  = rep(.teams, each = 30),
  years = round(pmax(rnorm(150, rep(c(6.2, 3.1, 2.4, 7.8, 4.5), each = 30),
                           rep(c(2.4, 1.6, 1.2, 3.0, 2.0), each = 30)), 0.2), 1)
)

# Two small samples, the values 1 to 4 and 1 to 5, for the box chapter's
# quartiles-against-hinges plot: with four values the box ends between them, with
# five it ends on them.
small_samples <- data.frame(
  sample = c(rep("four values", 4), rep("five values", 5)),
  value  = c(1, 2, 3, 4, 1, 2, 3, 4, 5)
)

# A coefficient plot's two ends, which is all `interval * bounds` needs.
coefs <- data.frame(
  term = c("Age", "Education", "Experience", "Region: North", "Region: South"),
  lo   = c(0.02, 0.31, 0.11, -0.24, -0.05),
  hi   = c(0.18, 0.55, 0.29,  0.06,  0.21)
)

# Out of order on purpose: `line` sorts by x, and this is how the chapter says so.
scrambled <- data.frame(year = c(1992, 1962, 2002, 1972, 1982),
                        life  = c(  68,   52,   71,   58,   63))

# An arrow and its label, the two layers an annotation is made of.
botswana_arrow <- data.frame(gdp = c(20000, 13100), life = c(45.5, 50.2))
botswana_label <- data.frame(gdp = 20500, life = 44.8, what = "Botswana")

# Two days, a reading every 15 minutes: `a` is the hour of the day, so the angle
# repeats, and `r` grows the whole time. A path joins the rows in time order and
# goes around twice; a line sorts by `a`, pairs each moment with the same moment
# of the other day, and goes around once. An angle that only grew drew the same
# spiral under both marks, which is what this table replaced.
spiral <- data.frame(a = rep(seq(0, 23.75, by = 0.25), 2),
                     r = seq(0.1, 4, length.out = 192))

income_note <- data.frame(gdp = 35000, life = 66,
                          what = "high income, short lives")

# -- Zone: regions named by their corners ------------------------------------
sales_box <- data.frame(start = 2015.0, end = 2019.0,
                        lower = 145.0, upper = 190.0)

# -- Zone: rectangles that are the data (funnel, waterfall, candlestick) ------
# A zone computes none of its sides. It draws between the columns `bounds()`
# names, so each chart's sides are arithmetic done here, before the plot, and
# the chapter shows the table and says how each column was computed. Until
# October 2026 these were R chunks in the chapter, which only R could spell.
#
# The waterfall's blocks and the candle bodies once carried `left` and `right`,
# the slot number +/- 0.35 (a body: +/- 0.3), only to leave a gap between
# neighbors. Since November 2026 a zone takes `style(gap = )` as a bar does, so
# the tables hold only where each block or body starts and ends.

# A sales funnel, in thousands of people: how many reached each stage, from each
# of two sources. Nothing in it is computed for the plot. The Bar chapter's
# `bar * sum * stack(baseline = "center")` adds the two sources and hangs each
# stage's bar so its middle is at zero, and `color(source)` splits it. Until
# November 2026 the table carried `lo`, `hi` and `mid` (-n/2, n/2 and 0) so a
# zone could draw the centered blocks. The stages are a factor so the axis keeps
# the order people move through them; the stage totals are 39, 27.4, 20.6, 11
# and 2.
.funnel_stages <- c("Website visit", "Downloads", "Potential customers",
                    "Requested price", "Invoice sent")
sales_funnel <- data.frame(
  stage  = factor(rep(.funnel_stages, 2), levels = .funnel_stages),
  source = factor(rep(c("Search", "Referral"), each = 5),
                  levels = c("Search", "Referral")),
  n      = c(24.0, 16.4, 12.1, 6.2, 1.1,
             15.0, 11.0,  8.5, 4.8, 0.9)
)
stopifnot(isTRUE(all.equal(as.numeric(tapply(sales_funnel$n, sales_funnel$stage, sum)),
                           c(39, 27.4, 20.6, 11, 2))))

# A project's schedule, in weeks: the week each task begins and the week it
# finishes, the shape a plan is kept in. The Zone chapter's
# `zone * bounds(begin, finish) + y(task)` draws one bar per task across the
# weeks: `task` is a category, so the pair bounds `x`. The tasks are a factor in
# the order the project runs.
.tasks <- c("Plan", "Design", "Build", "Test", "Launch")
schedule <- data.frame(
  task   = factor(.tasks, levels = .tasks),
  begin  = c(0, 2, 4, 9, 12),
  finish = c(2, 5, 10, 12, 13)
)

# The candles: `sessions` with each session's direction, for the color. The
# body needs no columns of its own: `zone * bounds(open, close)` draws the same
# rectangle whichever of the two is higher.
candles <- sessions
candles$dir <- ifelse(candles$close >= candles$open, "up", "down")

# -- Scales ------------------------------------------------------------------
receipts <- data.frame(
  store = c("North", "North", "South", "South"),
  sales = c(10.0, 90.0, 1.0, 9.0)
)

# A zero and a negative, so the log scale has something to refuse.
depth_readings <- data.frame(
  depth = c(1.0, 0.0, -4.0, 100.0),
  temp  = c(12.0, 14.0, 15.0, 9.0)
)

octaves <- data.frame(
  freq  = c(55.0, 110.0, 220.0, 440.0, 880.0, 1760.0),
  level = c(3.0, 6.0, 9.0, 7.0, 4.0, 2.0)
)

decay <- data.frame(
  hours  = 0:5 + 0.0,
  amount = exp(-(0:5)) * 100
)

revenue <- data.frame(
  day   = as.Date(paste0(1994:2019, "-06-30")),
  sales = c(52, 57, 55, 61, 64, 60, 68, 66, 71, 75, 74, 80, 78, 85,
            72, 72, 79, 84, 88, 87, 93, 96, 94, 101, 105, 103)
)

# The book's one table with a time rather than a date, which is why the writer
# above learned POSIXct.
monitoring <- data.frame(
  at   = as.POSIXct("2024-03-04 06:00", tz = "UTC") + 3600 * 0:36,
  load = round(40 + 25 * sin(0:36 / 4) + (0:36 %% 5))
)

# -- Transforms --------------------------------------------------------------
# Repeated countries, so `sum` has something to add up. The Bar chapter keeps
# its own copy of this shape inline, where the duplicate rows are the lesson.
medal_repeats <- data.frame(
  country = c("USA", "USA", "GBR", "GBR", "JPN"),
  gold    = c(10, 5, 8, 4, 6)
)

drawdown <- data.frame(
  quarter = rep(c("Q1", "Q2", "Q3"), 2),
  cost    = c(-5, -4, -6, -3, -2, -3),
  kind    = rep(c("refunds", "chargebacks"), each = 3))

# Both signs in one stack, which `stack` refuses.
mixed_signs <- data.frame(
  quarter = rep(c("Q1", "Q2", "Q3"), 2),
  amount  = c(5, 5, 5, 2, -3, 2),
  kind    = rep(c("sales", "returns"), each = 3))

# -- What the extensions compute (coverage.qmd) -----------------------------
# Plots people install a ggplot2 extension for that are a computation followed
# by an ordinary drawing: the host computes a small table, and gog draws it with
# the words it already has. These are those tables, computed here the way a
# reader's host would. None needs a declared order: each is written in the
# order its plot reads, and a category's axis place is where it first appears.

# Significance against a reference: a t-test of each species' petal length
# against setosa's, and each bracket as four corners for `path` to join in row
# order: up from setosa, across, and down to the species compared.
.petal_p <- function(b) stats::t.test(
  iris_flowers$petal_length[iris_flowers$species == "setosa"],
  iris_flowers$petal_length[iris_flowers$species == b])$p.value
.stars <- function(p) {
  if (p < 0.001) "***" else if (p < 0.01) "**" else if (p < 0.05) "*" else "ns"
}
petal_brackets <- data.frame(
  pair         = rep(c("versicolor", "virginica"), each = 4),
  species      = c("setosa", "setosa", "versicolor", "versicolor",
                   "setosa", "setosa", "virginica", "virginica"),
  petal_length = c(5.5, 5.7, 5.7, 5.5, 7.2, 7.4, 7.4, 7.2))
petal_stars <- data.frame(
  species      = c("versicolor", "virginica"),
  petal_length = c(5.7, 7.4),
  stars        = c(.stars(.petal_p("versicolor")), .stars(.petal_p("virginica"))))

# A survival curve with the numbers at risk: the Kaplan-Meier estimate for the
# 228 patients with advanced lung cancer in the `survival` package's `lung`
# data, by sex, and the patients still at risk every 200 days. `survival` is a
# recommended package, so every R installation carries it.
.fit <- survival::survfit(survival::Surv(time, status) ~ sex, data = survival::lung)
.sex <- function(strata) ifelse(sub("sex=", "", as.character(strata)) == "1", "Male", "Female")
.km  <- summary(.fit, censored = TRUE)
lung_survival <- rbind(
  data.frame(days = 0, surviving = 1, sex = c("Female", "Male")),
  data.frame(days = .km$time, surviving = round(.km$surv, 4), sex = .sex(.km$strata)))
lung_survival <- lung_survival[order(lung_survival$sex, lung_survival$days), ]
.risk <- summary(.fit, times = seq(0, 1000, by = 200), extend = TRUE)
lung_at_risk <- data.frame(days = .risk$time, sex = .sex(.risk$strata),
                           at_risk = .risk$n.risk)
lung_at_risk <- lung_at_risk[order(lung_at_risk$sex, lung_at_risk$days), ]

# Names at the ends of the lines: each of the five Asian countries in its last
# year, one row per line.
asia_2007 <- gapminder_asia[gapminder_asia$year == 2007, ]

# How sets overlap, as an UpSet plot: where 85 people get their news (invented
# counts). One row per combination, largest first, which is the order the bars
# stand in; one row per combination and source for the grid of dots; and the
# sources each combination joins, for `path`. Sources run Web, Paper, Radio,
# largest set first, so the grid lists them in that order from the top.
.combinations <- c("Web", "Paper", "Paper and web", "Radio", "Radio and web",
                   "Paper and radio", "All three")
.sources <- c("Web", "Paper", "Radio")
news_counts <- data.frame(combination = .combinations,
                          people = c(40, 12, 10, 8, 7, 5, 3))
.grid <- expand.grid(combination = .combinations, source = .sources,
                     stringsAsFactors = FALSE)
.in   <- .grid$combination == "All three" |
  mapply(grepl, tolower(.grid$source), tolower(.grid$combination), fixed = TRUE)
news_members <- data.frame(combination = .grid$combination, source = .grid$source,
                           member = ifelse(.in, "yes", "no"))
news_links <- news_members[news_members$member == "yes", c("combination", "source")]
news_links <- news_links[order(match(news_links$combination, .combinations),
                               match(news_links$source, .sources)), ]
stopifnot(sum(news_counts$people) == 85)

# A horizon chart: New York's daily high temperature from May to September
# 1973 (R's `airquality`), in degrees Fahrenheit, as the distance above or below
# the mean of those months, cut into three bands each way. The warm bands come
# first and the cool ones after, each lighter band before the darker one drawn
# over it, since a band is drawn in the order it first appears.
.aq  <- datasets::airquality
.dev <- .aq$Temp - mean(.aq$Temp)
.fold <- max(abs(.dev)) / 3
.band <- function(name, v, b) data.frame(
  month = month.name[.aq$Month], day = .aq$Day, band = name,
  degrees = round(pmin(pmax(v - (b - 1) * .fold, 0), .fold), 3))
nyc_horizon <- rbind(
  .band("warm", .dev, 1), .band("warmer", .dev, 2), .band("warmest", .dev, 3),
  .band("cool", -.dev, 1), .band("cooler", -.dev, 2), .band("coolest", -.dev, 3))

# -- Four experiments, from R's `datasets` (cookbook/experiments.qmd) --------
# Designed studies, each as R ships it with its codes written out as words.
# `PlantGrowth`: the dried weight of 30 plants, 10 under a control and 10 under
# each of two treatments.
plants <- data.frame(
  treatment = c(ctrl = "control", trt1 = "treatment 1",
                trt2 = "treatment 2")[as.character(datasets::PlantGrowth$group)],
  weight    = datasets::PlantGrowth$weight, row.names = NULL)
stopifnot(nrow(plants) == 30)

# `ToothGrowth`: the length of the odontoblasts in 60 guinea pigs, given vitamin
# C at three doses (mg a day) as orange juice or as ascorbic acid. The dose is
# written as text, so it is a category of three, read in its declared order.
tooth_growth <- data.frame(
  supplement = c(OJ = "orange juice",
                 VC = "ascorbic acid")[as.character(datasets::ToothGrowth$supp)],
  dose       = format(datasets::ToothGrowth$dose, drop0trailing = TRUE, trim = TRUE),
  length     = datasets::ToothGrowth$len, row.names = NULL)
stopifnot(nrow(tooth_growth) == 60, setequal(tooth_growth$dose, c("0.5", "1", "2")))

# `sleep`: the extra hours of sleep of 10 patients, each given both drugs, so a
# patient is a pair of rows.
sleep_trial <- data.frame(
  patient = as.character(datasets::sleep$ID),
  drug    = paste("drug", datasets::sleep$group),
  extra   = datasets::sleep$extra)
stopifnot(nrow(sleep_trial) == 20)

# `ChickWeight`: the weight in grams of 50 chicks on four diets, weighed at
# birth, every second day to day 20, and on day 21. A chick is named by its
# number, as text.
chicks <- data.frame(
  chick  = as.character(datasets::ChickWeight$Chick),
  diet   = paste("diet", datasets::ChickWeight$Diet),
  day    = datasets::ChickWeight$Time,
  weight = datasets::ChickWeight$weight)
stopifnot(nrow(chicks) == 578, length(unique(chicks$chick)) == 50)

# A t-test of each treatment's weights against the control's, as the host would
# compute it, with the stars `.stars` gives (above), and the heaviest plant of
# each treatment, which is where its stars are written.
.plant_p <- function(t) stats::t.test(plants$weight[plants$treatment == t],
                                      plants$weight[plants$treatment == "control"])$p.value
.treated <- c("treatment 1", "treatment 2")
plant_tests <- data.frame(
  treatment = .treated,
  p_value   = round(vapply(.treated, .plant_p, 0), 3),
  stars     = vapply(vapply(.treated, .plant_p, 0), .stars, ""),
  weight    = vapply(.treated, function(t) max(plants$weight[plants$treatment == t]), 0),
  row.names = NULL)
stopifnot(identical(plant_tests$stars, c("ns", "*")))

# -- crop_response: two sheets over one floor ---------------------------------
# Simulated, and said so where the surface chapter draws it: wheat yield (t/ha)
# over a grid of nitrogen (kg/ha) and water (mm), for two varieties. The hardy
# one leads where both are short and levels off early; the high-yield one
# overtakes it as both rise. So the two sheets cross along a diagonal, which is
# what `group(variety)` on a surface has to show: one sheet per variety, their
# faces sorted together so each passes through the other. Every crossing holds a
# row for each variety, the table a surface refuses without `group`.
.cr <- expand.grid(nitrogen = seq(0, 200, by = 40), water = seq(100, 500, by = 80))
crop_response <- rbind(
  data.frame(.cr, variety = "Hardy", yield = round(with(.cr,
    2.6 + 1.6 * (1 - exp(-nitrogen / 60)) + 1.4 * (1 - exp(-(water - 50) / 90))), 2)),
  data.frame(.cr, variety = "High-yield", yield = round(with(.cr,
    0.8 + 3.4 * (1 - exp(-nitrogen / 90)) + 3.6 * (1 - exp(-(water - 50) / 260))), 2)))
# One crossing's two rows side by side, so the chapter's table view shows the
# two varieties at one crossing, which is the point it makes about the table.
crop_response <- crop_response[order(rep(seq_len(36), 2), rep(1:2, each = 36)), ]
rownames(crop_response) <- NULL
.hardy <- crop_response$yield[crop_response$variety == "Hardy"]
.high  <- crop_response$yield[crop_response$variety == "High-yield"]
stopifnot(
  nrow(crop_response) == 6 * 6 * 2,
  all(table(crop_response$variety) == 36),
  # The sheets cross: each variety leads somewhere on the floor.
  any(.hardy > .high), any(.hardy < .high)
)
rm(.hardy, .high)
rm(.cr)

# -- mpg: the EPA's fuel economy figures, from the ggplot2 package ------------
# 234 versions of 38 car models, from 1999 and 2008, from fueleconomy.gov. Read from
# ggplot2's copy, so this generator needs ggplot2 and the book does not. Kept
# whole, every column, because it is the table readers of ggplot2 know by name.
# `cyl` counts cylinders, and the book facets by it, so it is written as text and
# declared in the order of the count in `data.R`.
mpg <- as.data.frame(ggplot2::mpg)
mpg$cyl <- as.character(mpg$cyl)
stopifnot(nrow(mpg) == 234, ncol(mpg) == 11)

# -- diamonds: the prices of 53,940 diamonds, from the ggplot2 package --------
# Every row of ggplot2's copy, and only the three columns the book draws: the
# weight in carats, the depth as a percentage of the width, and the price in US
# dollars. The other seven would more than double the file, and the parity corpus
# stores a copy of every table a plot draws, so they would be paid for twice.
diamonds <- as.data.frame(ggplot2::diamonds)[, c("carat", "depth", "price")]
stopifnot(nrow(diamonds) == 53940, !anyNA(diamonds))

# The same `gog-cli/` marker `data.R` and `setup.R` walk up for, so all three
# agree about where the repository is regardless of the working directory.
.gog_out <- local({
  for (up in c(".", "..", "../..", "../../..")) {
    if (dir.exists(file.path(up, "gog-cli")))
      return(normalizePath(file.path(up, "book", "data"), mustWork = FALSE))
  }
  stop("make-data.R: cannot find the repository root from ", getwd())
})
dir.create(.gog_out, showWarnings = FALSE, recursive = TRUE)

# -- The trade table's economies, one row each (Network) ----------------------
# The node table beside `trade_partners`: each of its fifteen economies with its
# 2007 row of gapminder (`continent`, `population`, `gdp`). It is made here, after
# `.gog_out`, because it reads the hand-typed trade table back from that folder. A
# node table names each node as the edge table writes it, and gapminder writes
# Korea as "Korea, Rep.", so that one name is changed to the trade table's.
.trade <- utils::read.csv(file.path(.gog_out, "trade_partners.csv"),
                          stringsAsFactors = FALSE)
.traders <- sort(unique(c(.trade$exporter, .trade$importer)))
trade_countries <- gapminder_2007[, c("country", "continent", "population", "gdp")]
trade_countries$country[trade_countries$country == "Korea, Rep."] <- "Korea"
trade_countries <- trade_countries[trade_countries$country %in% .traders, ]
trade_countries <- trade_countries[order(trade_countries$country), ]
trade_countries$gdp <- round(trade_countries$gdp)
rownames(trade_countries) <- NULL
stopifnot(nrow(trade_countries) == 15, identical(trade_countries$country, .traders))

# A node table with more rows than the edges name (Network): the fifteen, and the
# four other countries of 2007 with more than 100 million people. No row of
# `trade_partners` names those four, so each is drawn as a dot with no strokes.
.populous <- gapminder_2007[gapminder_2007$population > 1e8 &
                              !gapminder_2007$country %in% c(.traders, "Korea, Rep."),
                            c("country", "continent", "population", "gdp")]
.populous$gdp <- round(.populous$gdp)
more_countries <- rbind(trade_countries, .populous)
more_countries <- more_countries[order(more_countries$country), ]
rownames(more_countries) <- NULL
stopifnot(nrow(more_countries) == 19,
          setequal(setdiff(more_countries$country, .traders),
                   c("Bangladesh", "Indonesia", "Nigeria", "Pakistan")))

# `environment()` rather than `globalenv()`: run by Rscript the two are the same,
# but `sys.source(..., envir = e)` puts the frames in `e` and this wrote zero
# files in that case — silently, which is the worst way for a generator to fail.
.gog_env <- environment()
.gog_frames <- sort(Filter(function(n) is.data.frame(get(n, envir = .gog_env)),
                           ls(envir = .gog_env)))
# A frame whose bytes did not change is left alone rather than rewritten.
# `data/` is one of the book's `resources:`, and a running `quarto preview` reads
# a new timestamp there as a changed project, so rewriting all of them to add
# one table re-rendered every chapter on its next visit.
.gog_changed <- character()
for (.n in .gog_frames) {
  .d <- get(.n, envir = .gog_env)
  .flat <- as.data.frame(lapply(.d, .gog_as_csv), stringsAsFactors = FALSE,
                         check.names = FALSE)
  .path <- file.path(.gog_out, paste0(.n, ".csv"))
  .tmp <- tempfile(fileext = ".csv")
  write.csv(.flat, .tmp, row.names = FALSE, quote = TRUE, na = "")
  .same <- file.exists(.path) && file.size(.path) == file.size(.tmp) &&
    identical(readBin(.path, "raw", file.size(.path)), readBin(.tmp, "raw", file.size(.tmp)))
  if (!.same) {
    file.copy(.tmp, .path, overwrite = TRUE)
    .gog_changed <- c(.gog_changed, .n)
  }
  unlink(.tmp)
}
cat("wrote", length(.gog_changed), "of", length(.gog_frames), "CSVs to", .gog_out,
    if (length(.gog_changed)) paste0("(", paste(.gog_changed, collapse = ", "), ")"),
    "\n")

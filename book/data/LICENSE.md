# The book's example data — provenance and terms

These CSVs are the tables every chapter of *gog: A Grammar of Graphics* draws
from. They are published so that a reader can run the manual's examples in R,
Python, Julia or JavaScript, rather than only read them.

They are built by `book/R/make-data.R`, or downloaded from public records by
`book/R/fetch-data.R`, and read by `book/R/data.R`. One, `trade_partners`, was
typed by hand and is kept as written. The ruling that put them
here is spec §20, "The cast is fetched, not shipped".

Seven tiers, and they are not under one license.

## Original to this book — Apache License 2.0

These frames are written out as literals or generated from a fixed seed by
this project's author, and carry the same license as the rest of the code:

`actuals` · `botswana_arrow` · `botswana_label` · `budget` · `candles` · `capitals` ·
`cashflow` · `census` · `census_busan` · `census_seoul` · `channel_sales` · `cities` · `coarse` · `coefs` · `commutes` ·
`crop_response` ·
`day_cycle` · `decay` · `departments` · `depth_readings` · `descent_steps` · `descent_surface` · `drawdown` ·
`equator` · `far_north` · `fine` · `flight` · `food_groups` · `forecast` · `forecast_bands` · `forecast_from_2024` ·
`income` · `income_note` · `inventory` · `life_bands` · `listening` · `medal_repeats` ·
`medals` · `meridian_circle` · `meridians` · `milestones` · `mixed_signs` · `monitoring` · `news_counts` ·
`news_links` · `news_members` · `nutrient_scores` · `nutrients` · `octaves` · `petal_brackets` · `policy_rates` · `quarterly` · `receipts` ·
`recessions` · `revenue` · `ripples` · `routes` · `sales_box` · `sales_funnel` · `schedule` · `score_band` ·
`scrambled` · `sessions` · `six_weeks` · `small_samples` · `speed_target` · `spending` · `spiral` ·
`target_band` · `team_trend` · `tenure` · `thermal_marks` ·
`thermal_moments` · `thermals` · `tide` · `trade_partners` · `winds`

Illustrative rather than authoritative. `census` is two plausible city age
profiles, not a census, and `census_busan` and `census_seoul` are its rows for each city; `medals` is a medal table's shape, not a record of any
particular games; `trade_partners` is a few trade relations at roughly their
size, rounded by hand to the nearest five billion dollars, not a trade record. Do not cite them as data about the world.

## Derived from gapminder — CC0 1.0 (public domain)

These frames are cuts of the `gapminder` R package's table, with three columns
renamed for readability (`gdpPercap` → `gdp`, `lifeExp` → `life`,
`pop` → `population`). Some are derivations rather than cuts. `gm_europe_cdf` is
`gm_europe`'s life expectancies sorted, with the running share of countries
beside each one. `gm_twelve_gap` is twelve countries' life expectancies beside
each year's median over all 142 countries, with the difference between them.
`gm_logged` is `gapminder_2007` with `log_gdp`, the base-10 logarithm of `gdp`, and
`gm_four` is four years of `gm_all` with `period`, the year as a label.
`continents_2007` has one row for each continent in `gapminder_2007`, with its
number of countries and the mean of their `gdp`, rounded to whole dollars.
`continent_means` has one row for each continent, with the mean of its countries'
`life`, rounded to one decimal. `life_ranges` has one row for each continent, with
the lowest and the highest `life` of its countries and their number.
`gm_sizes` is `gapminder_2007` with `country_size`: `large` for a population of
50 million or more, `small` otherwise. `gm_landlocked` is `gapminder_2007` with
`landlocked`: `TRUE` for the 26 countries with no coastline in 2007. `world_median` is the median `life` of the
142 countries in `gapminder_2007`, rounded to one decimal. `japan_measures` holds
Japan's `life` and `gdp` from `gm_all`, one row for each year and measure, with
`life` rounded to one decimal and `gdp` to whole dollars. `trade_countries` holds
the 2007 rows of the fifteen countries `trade_partners` names, with `gdp` rounded
to whole dollars and "Korea, Rep." written as `Korea`, as the trade table writes it.
`more_countries` holds the same fifteen rows and four more, with `gdp` rounded the
same way. The four are the 2007 rows of Bangladesh, Indonesia, Nigeria and
Pakistan, which had more than 100 million people.

`gm_all` · `gapminder_2007` · `gapminder_asia` · `asia_2007` · `gm_asia` · `gm_continents` · `gm_eras` ·
`gm_europe` · `gm_europe_cdf` · `gm_twelve` · `gm_twelve_2007` · `gm_twelve_ends` · `gm_twelve_gap` ·
`gm_four` · `gm_logged` · `gm_past60` · `gm_populous` · `gm_sizes` · `gm_landlocked` · `gm_top` · `recent` · `three_continents` ·
`two_readings` · `world_median` · `continents_2007` · `continent_means` · `life_ranges` · `japan_measures` ·
`trade_countries` · `more_countries`

`population_spikes`, `filled`, `eras` and `enclave` draw on this table and on
Natural Earth's, below. `population_spikes` is a country's population set at the
middle of its own outline. `filled` is the outlines with each country's 2007 life
expectancy. `eras` is the same for 1957 and for 2007, one copy per year.
`enclave` is South Africa and Lesotho alone, with their 2007 values.

The `gapminder` package is released under **CC0 1.0**, a public domain
dedication, so no permission or attribution is required. It is credited anyway:
the package is by Jennifer Bryan, and the underlying figures are the Gapminder
Foundation's — <https://www.gapminder.org/data/>. The Foundation releases its own
material under the Creative Commons Attribution 4.0 license and asks for this
credit, which is given here and in the book: *Based on free material from
GAPMINDER.ORG, CC-BY LICENSE.*

## Derived from R's `datasets` package and HistData — GPL-2 | GPL-3

These frames are reshaped from tables that ship with R itself, and one from
Michael Friendly's HistData package, which carries the same license:

| Frame | From | Reshaping |
|---|---|---|
| `iris_flowers` | `datasets::iris` | columns renamed to bare words |
| `petals` | `datasets::iris` | `iris_flowers` without the setosa rows |
| `iris_predicted` | `datasets::iris` | each flower's species beside a species predicted from petal length alone |
| `species_means` | `datasets::iris` | each species' mean petal length and mean sepal length, each with one standard deviation below and above it, rounded to two decimals |
| `iris_measurements` | `datasets::iris` | one row for each flower and measurement, with each measurement also standardized to a mean of 0 and a standard deviation of 1 |
| `maunga_whau` | `datasets::volcano` | matrix unrolled to long form, every second row and column |
| `peak` | `datasets::volcano` | `maunga_whau` with the crossings around the summit left out |
| `band` | `datasets::volcano` | `maunga_whau` with a `side` column naming the north and south slopes |
| `relief` | `datasets::volcano` | `maunga_whau` with a `steepness` column, the change in elevation to the next crossing north and to the next crossing east, combined |
| `petal_stars` | `datasets::iris` | a t-test of each species' petal length against setosa's, written as significance stars |
| `nyc_horizon` | `datasets::airquality` | New York's daily high temperature, May to September 1973, as the distance from the mean of those months, cut into three bands each way |
| `quakes_fiji` | `datasets::quakes` | depth negated to an elevation, and cut into 90 km bands |
| `titanic` | `datasets::Titanic` | the four-way table unrolled to long form, columns renamed to bare words, rows sorted by class, sex, age and survived, in the order the book draws them |
| `nightingale` | `HistData::Nightingale` | the monthly deaths from each of three causes unrolled to long form, one row per month and cause; `period` names the year of the war, April to March, and the rates and army sizes are left out |
| `plants` | `datasets::PlantGrowth` | `group` renamed `treatment`, its codes written out as control, treatment 1 and treatment 2 |
| `plant_tests` | `datasets::PlantGrowth` | a t-test of each treatment's weights against the control's, its p-value rounded to three decimals and written as significance stars, beside the treatment's heaviest plant |
| `tooth_growth` | `datasets::ToothGrowth` | columns renamed to bare words, the supplement's codes written out as orange juice and ascorbic acid, the dose written as text |
| `sleep_trial` | `datasets::sleep` | columns renamed to bare words, each drug named drug 1 or drug 2 |
| `chicks` | `datasets::ChickWeight` | columns renamed to bare words, each diet named diet 1 to diet 4 |

**These are GPL, and that is why nothing here is shipped inside a package.** R's
`datasets` is licensed GPL-2 | GPL-3, and HistData `GPL`, which R reads as the
same two versions. That is copyleft, and it cannot be absorbed into an
Apache-2.0 wheel or tarball. Hosting them beside the book is ordinary
distribution, which the GPL permits when its terms travel with the files — this
note is that. A reader who uses these frames is using GPL data and should
treat it accordingly.

The underlying observations are old and public: Edgar Anderson's iris
measurements published by R. A. Fisher in 1936, a 1967 topographic survey of
Maungawhau in Auckland, seismic events near Fiji, the deaths in the British
army in the Crimean War from 1854 to 1856, which Florence Nightingale compiled
and which Pearson and Short transcribed in 2007, and four experiments: plants
grown under two treatments, which Dobson printed in 1983, guinea pigs given
vitamin C (Crampton, 1947), two sleeping drugs tried on the same ten patients
(Cushny and Peebles, 1905), and chicks weighed on four diets (Crowder and Hand,
1990). The GPL attaches to the packages' compilations of them, not to the
facts.

## Derived from the survival package — LGPL (≥ 2)

Two frames come from the `lung` table of Terry Therneau's `survival` package, a
recommended package that R's standard installers include:

| Frame | From | Reshaping |
|---|---|---|
| `lung_survival` | `survival::lung` | the Kaplan-Meier estimate of the share surviving, by sex, at each day it changes |
| `lung_at_risk` | `survival::lung` | the patients still at risk every 200 days, by sex |

`survival` is licensed **LGPL (≥ 2)**. As with the GPL tables above, nothing
here is shipped inside a package; the files are hosted beside the book with
these terms. The observations are the survival times of 228 patients with
advanced lung cancer from the North Central Cancer Treatment Group, published by
Loprinzi and colleagues in 1994.

## Derived from Natural Earth — public domain

One frame carries the world's coastlines and borders, and one more is cut from it:

| Frame | From | Reshaping |
|---|---|---|
| `world_borders` | Natural Earth `ne_110m_admin_0_countries` | polygons unrolled to one row per vertex, rings numbered into `piece`, simplified to four tenths of a degree with each shared border simplified once, so neighbors keep the same border points; Antarctica dropped |
| `greenland_africa` | `world_borders` | the rows of Greenland and of the countries of Africa, with a `region` column naming which of the two |

Natural Earth places its data in the **public domain** and asks for no
permission and no attribution: *"All versions of Natural Earth raster and vector
map data found on this website are in the public domain. You may use the maps in
any manner, including modifying the content and design, electronic
dissemination, and offset printing."* It is credited here because saying where a
map came from is good practice, not because the terms require it.

The reshaping is what makes it a table rather than a shapefile, and it is the
same shape any boundary data has to arrive in: **one row per vertex**, with a
column naming the ring each vertex belongs to. A country is not always one
closed shape — islands are separate rings, and a country lying wholly inside
another is a ring of its own — so `piece` counts rings, not countries.

Simplified at roughly a third of a degree, which is invisible at the size the
book draws and is what keeps the file small. Antarctica is dropped because at
this resolution its coastline is a ragged strip cut off at the bottom of the
data rather than a shape, and a reader would fairly read that as a bug.

## The EPA's fuel economy figures, from the ggplot2 package — public domain

`mpg` is the `mpg` table of the ggplot2 R package, written out unchanged except
that `cyl`, the number of cylinders, is written as text so that a facet can name
its panels. It holds 234 versions of 38 car models, from the 1999 and 2008 model
years, built by `book/R/make-data.R` from ggplot2's copy.

The figures are the US Environmental Protection Agency's, published at
<https://fueleconomy.gov/>. Works of the United States government are in the
public domain in the United States. ggplot2, which selected and packaged them, is
released under the MIT license, by Hadley Wickham and the ggplot2 authors.

## The prices of diamonds, from the ggplot2 package — MIT

`diamonds` holds three columns of the `diamonds` table of the ggplot2 R package:
`carat`, the weight; `depth`, the total depth as a percentage of the mean
diameter; and `price`, in US dollars. It keeps all 53,940 rows and leaves out the
other seven columns. It is built by `book/R/make-data.R` from ggplot2's copy.

The table was collected and published by Hadley Wickham and the ggplot2 authors
as part of ggplot2, which is released under the MIT license:

> Copyright (c) 2025 ggplot2 core developer team
>
> Permission is hereby granted, free of charge, to any person obtaining a copy of
> this software and associated documentation files (the "Software"), to deal in
> the Software without restriction, including without limitation the rights to
> use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of
> the Software, and to permit persons to whom the Software is furnished to do so,
> subject to the following conditions:
>
> The above copyright notice and this permission notice shall be included in all
> copies or substantial portions of the Software.
>
> THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
> IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS
> FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR
> COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN
> AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION
> WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

## Public records of US government agencies — public domain

Five frames are real observations, downloaded and reshaped by
`book/R/fetch-data.R`:

| Frame | From | Reshaping |
|---|---|---|
| `cyclones` | NOAA National Centers for Environmental Information, International Best Track Archive for Climate Stewardship (IBTrACS), version 4.01 | storms whose one-minute wind (`USA_WIND`) reached 64 knots, 1980 to 2025; a position every twelve hours while the wind was at least 34 knots; `spur` tracks dropped; each storm named by its name and first year, or by IBTrACS's identifier when it has no name of its own; `category` is its highest Saffir-Simpson category, in three bands |
| `storm_seasons` | the same IBTrACS file as `cyclones` | the same storms, each counted once, in the month and hemisphere of its first position in `cyclones` and in the Saffir-Simpson category of its highest wind, all five categories; one row for each month, category and hemisphere that has a storm |
| `quakes_2011` | US Geological Survey, ANSS Comprehensive Earthquake Catalog (ComCat) | every earthquake of magnitude 5 or more in 2011, with a row in the week it struck and in each of the next three weeks; `age` says which |
| `us_counties` | US Census Bureau, 2023 Cartographic Boundary File for counties at 1:20,000,000, and the 2023 Small Area Income and Poverty Estimates (SAIPE) | the counties of the 48 states between Canada and Mexico, and the District of Columbia; polygons unrolled to one row per vertex, rings named in `piece`, simplified to a twentieth of a degree with each shared border simplified once, and a ring that would close up kept finer; `poverty` is the estimated percent of people of all ages in poverty, joined by FIPS code to every row of the county's outline |
| `ohio_turnout` | US Election Assistance Commission, Election Administration and Voting Survey (EAVS) for 2016, 2020 and 2024; US Census Bureau, Citizen Voting Age Population (CVAP) special tabulations from the American Community Survey, 2012–2016, 2016–2020 and 2020–2024; and the county outlines of `us_counties` | Ohio's 88 counties, once for each election; outlines simplified to a two-hundredth of a degree, each shared border once; `turnout` is EAVS item F1a, the ballots counted, as a percent of the CVAP estimate for the five years ending in the election year, joined by FIPS code to every row of the county's outline |

Works of the United States government are in the public domain in the United
States, and all four agencies publish these records for use without
restriction. They ask to be credited, and they are credited here:

- Knapp, K. R., M. C. Kruk, D. H. Levinson, H. J. Diamond, and C. J. Neumann
  (2010). The International Best Track Archive for Climate Stewardship
  (IBTrACS): unifying tropical cyclone best track data. *Bulletin of the
  American Meteorological Society* 91, 363–376.
- Gahtan, J., K. R. Knapp, C. J. Schreck III, H. J. Diamond, J. P. Kossin, and
  M. C. Kruk (2024). International Best Track Archive for Climate Stewardship
  (IBTrACS) Project, Version 4.01. NOAA National Centers for Environmental
  Information. <https://doi.org/10.25921/82ty-9e16>
- U.S. Geological Survey, Earthquake Hazards Program. ANSS Comprehensive
  Earthquake Catalog (ComCat). <https://earthquake.usgs.gov/data/comcat/>
- U.S. Census Bureau (2024). 2023 Cartographic Boundary Files, counties,
  1:20,000,000. <https://www.census.gov/geographies/mapping-files/time-series/geo/cartographic-boundary.html>
- U.S. Census Bureau (2024). Small Area Income and Poverty Estimates (SAIPE),
  2023. <https://www.census.gov/programs-surveys/saipe.html>
- U.S. Election Assistance Commission. Election Administration and Voting
  Survey (EAVS), 2016, 2020 and 2024.
  <https://www.eac.gov/research-and-data/datasets-codebooks-and-surveys>
- U.S. Census Bureau. Citizen Voting Age Population by Race and Ethnicity,
  special tabulations from the American Community Survey, 2012–2016,
  2016–2020 and 2020–2024.
  <https://www.census.gov/programs-surveys/decennial-census/about/voting-rights/cvap.html>

IBTrACS gathers each storm's record from the forecasting agencies that tracked
it, in several countries. The wind speeds used here are the US agencies' own,
averaged over one minute, which is the measure the Saffir-Simpson scale is
defined on.

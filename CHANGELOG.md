# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.8.0](https://github.com/FusionStreak/FusionSnake/compare/v0.7.0...v0.8.0) (2026-12-14)


### Features

* **arena:** fetch Arena game facts and ratings in the background ([74b4227](https://github.com/FusionStreak/FusionSnake/commit/74b42271c34b8111de6f158a369400f2a367d9fa))
* **arena:** parse Arena API config ([ab6d000](https://github.com/FusionStreak/FusionSnake/commit/ab6d00007f5fef18dd9bfafdd0121fb51e600ae1))
* **arena:** parse Arena game, ratings and leaderboard responses ([4712830](https://github.com/FusionStreak/FusionSnake/commit/471283005e2c1d31439217e037fcd396aebabe2f))
* **dashboard:** add Arena rating chart and deaths panel ([0fc299b](https://github.com/FusionStreak/FusionSnake/commit/0fc299b0c0e49e7f2bfbafbbe3f875cceb32622f))
* **dashboard:** show placement, death and rating change per game ([d9a3ced](https://github.com/FusionStreak/FusionSnake/commit/d9a3ced00ece0f2ab04dbd5d14d626d88169947d))
* **db:** add Arena tables and record our per-game snake id ([1f5b631](https://github.com/FusionStreak/FusionSnake/commit/1f5b631debea1084badfb0a70e7f047b9105988d))
* **db:** store Arena game facts, ratings and leaderboards ([52a7eae](https://github.com/FusionStreak/FusionSnake/commit/52a7eaef75f8cd33c928472d667daa8ea79ff463))
* record player count per game and treat Duels as Standard ([53e3c9b](https://github.com/FusionStreak/FusionSnake/commit/53e3c9b5b19aad99d316393759abfad51d253ee8))
* **stats:** expose Arena placement, deaths and rating ([25bc675](https://github.com/FusionStreak/FusionSnake/commit/25bc675ac860ff2ce24840dd4c053e0b9291007c))


### Bug Fixes

* **arena:** back off retries for stuck Arena games ([3e480da](https://github.com/FusionStreak/FusionSnake/commit/3e480da567fd5965b449f2816c60775bc63ccad8))
* **arena:** record untracked games' source from the User-Agent ([bf6c7e6](https://github.com/FusionStreak/FusionSnake/commit/bf6c7e6a00f23a7c8778b180c12050c89c808acf))
* **dashboard:** humanize hyphenated Arena death causes ([86c9519](https://github.com/FusionStreak/FusionSnake/commit/86c9519c5a1e1c2b2b6a439d71ce06387f873507))
* **db:** log Arena query failures once ([5b5805d](https://github.com/FusionStreak/FusionSnake/commit/5b5805de4c8497beecef2a22b1bf7f73c5d38032))
* **deps:** bump serde_json to 1.0.157 for RustSec advisories ([a66b61b](https://github.com/FusionStreak/FusionSnake/commit/a66b61ba449de73f8ad8e6e351f4c483bbfe2453))

## [0.7.0](https://github.com/FusionStreak/FusionSnake/compare/v0.6.3...v0.7.0) (2026-12-06)


### Features

* add /stats/params comparison and filters on /stats/history ([a4d6091](https://github.com/FusionStreak/FusionSnake/commit/a4d60911b744e01c85ebf78aa0e186dbcb2fc534))
* add /status and /status/active-games ([372d392](https://github.com/FusionStreak/FusionSnake/commit/372d392fcb0083d3c8fde08da3368a434ace4f34))
* **dashboard:** API client, helpers and hash router ([2b948c0](https://github.com/FusionStreak/FusionSnake/commit/2b948c04afc0ec351e41b5ebd7c430c3f045a8f5))
* **dashboard:** dark mode toggle ([65dc3fa](https://github.com/FusionStreak/FusionSnake/commit/65dc3fa26401a42de892dafed31f95a6321e5639))
* **dashboard:** import params from pasted or uploaded JSON ([792c714](https://github.com/FusionStreak/FusionSnake/commit/792c7148f41889defb2c9b18ff7e78a3537bd005))
* **dashboard:** overview with status, active games and params comparison ([3eb8590](https://github.com/FusionStreak/FusionSnake/commit/3eb8590281a435c59697c490d9d4305bf952a328))
* **dashboard:** params editor with history and diffs ([161f4e8](https://github.com/FusionStreak/FusionSnake/commit/161f4e8ddf16a1d6fa9a8414fd90357cffb53ab9))
* **dashboard:** scaffold Vite + Svelte app ([e155b89](https://github.com/FusionStreak/FusionSnake/commit/e155b89c7d207ec0c889e5f0e3c1816be7e3868f))
* embed and serve the dashboard at /dashboard/ ([5edeeb3](https://github.com/FusionStreak/FusionSnake/commit/5edeeb3c98aa17e1ad300d7c06cba523682a7d43))
* record params history and expose /&lt;engine&gt;/config/history ([603eb64](https://github.com/FusionStreak/FusionSnake/commit/603eb64c59190788151c27de0523a16fe68da8e1))


### Bug Fixes

* credit each game to the params it started with ([594f672](https://github.com/FusionStreak/FusionSnake/commit/594f6720f9fa7ccbb76014eae476d3251726e3db))
* **dashboard:** allow inlined fonts in the CSP; document blocked port 6666 ([6d6cb40](https://github.com/FusionStreak/FusionSnake/commit/6d6cb4026b95a1678cdcc4c52398c67596bba442))
* **dashboard:** chart a rolling 20-game win rate ([1369939](https://github.com/FusionStreak/FusionSnake/commit/1369939791364fd7404f805557a4afe1e2d8cd76))
* **dashboard:** ignore poll responses that land after teardown ([eee1918](https://github.com/FusionStreak/FusionSnake/commit/eee1918a510e20f133a4294091fa4c40e8400a4a))
* **dashboard:** set page title and drop the Vite favicon ([a4a61b4](https://github.com/FusionStreak/FusionSnake/commit/a4a61b4bc5e0405638cf9d42f68969d7b3cd5b86))
* **dashboard:** show last activation in params history ([a54eb29](https://github.com/FusionStreak/FusionSnake/commit/a54eb29caf11a819f23066f1e8876a47fcfe25c6))
* **dashboard:** show status and active-games fetch errors ([91d13ba](https://github.com/FusionStreak/FusionSnake/commit/91d13ba5216ce7ed6d05c1082f162d2c0e0c9abe))
* make rust-embed visible to cargo machete; honour SKIP_DASHBOARD_BUILD=0 ([88effdd](https://github.com/FusionStreak/FusionSnake/commit/88effddbece2c17137d50a750ea2ad9509ef3b22))
* order params history by last activation ([4f6289b](https://github.com/FusionStreak/FusionSnake/commit/4f6289b3ec1bb729b6d6fac6fefe7a44b601df9b))
* rerun dashboard build when Vite/TS config or public assets change ([a35b1b4](https://github.com/FusionStreak/FusionSnake/commit/a35b1b4589a8a9b6dd9f2e87e8facfd99a5db9f1))

## [0.6.3](https://github.com/FusionStreak/FusionSnake/compare/v0.6.2...v0.6.3) (2026-12-02)


### Bug Fixes

* **deps:** drop unused actix-web cookies and http2 features ([72efa2d](https://github.com/FusionStreak/FusionSnake/commit/72efa2d321f0bddff06406938ed727a4e4859680))

## [0.6.2](https://github.com/FusionStreak/FusionSnake/compare/v0.6.1...v0.6.2) (2026-12-02)


### Bug Fixes

* store standard engine params beside the database by default ([4c32a30](https://github.com/FusionStreak/FusionSnake/commit/4c32a30542c0658bb28d9c9192faf0d727ee8a65))

## [0.6.1](https://github.com/FusionStreak/FusionSnake/compare/v0.6.0...v0.6.1) (2026-11-21)


### Bug Fixes

* remove compatibility re-exports from the server crate ([0aaa339](https://github.com/FusionStreak/FusionSnake/commit/0aaa3397375c8fcccbfeee262b811f42c75e1a25))
* replace unmaintained chrono with time ([ac97ca4](https://github.com/FusionStreak/FusionSnake/commit/ac97ca4eb43202d461662d156f6e9c846fa5d8f7))

## [0.6.0](https://github.com/FusionStreak/FusionSnake/compare/v0.5.0...v0.6.0) (2026-11-21)


### Features

* add CMA-ES parameter tuning to the arena ([0c392d6](https://github.com/FusionStreak/FusionSnake/commit/0c392d6677f47709aefbd009c6c00d79d754c57a))
* add offline match arena with deterministic search limit ([ff4d2f9](https://github.com/FusionStreak/FusionSnake/commit/ff4d2f9982003ec16242d9a444c9515ad6ee4a4e))
* add statistical params promotion test ([5040f17](https://github.com/FusionStreak/FusionSnake/commit/5040f17922f3c41d29eaa51685e6756a5b3d359a))
* make health-tier multipliers tunable ([47ac1cc](https://github.com/FusionStreak/FusionSnake/commit/47ac1ccaa3a51b9d6e5e5e8fb140ccbbbcd9c5be))
* record params hash and version on game outcomes ([32b865d](https://github.com/FusionStreak/FusionSnake/commit/32b865d23a308ac305e18ccd1a7ccbee2dbcffe2))


### Bug Fixes

* apply desperate food multiplier once ([1ad209e](https://github.com/FusionStreak/FusionSnake/commit/1ad209e99362e4901e22244c4d8a5749c44faca5))
* apply hazard damage before feeding and skip it on food ([713fe27](https://github.com/FusionStreak/FusionSnake/commit/713fe275fbcd5059c017c2372cee6ca0eddf55b2))
* let snakes at zero health survive by eating ([34e69f8](https://github.com/FusionStreak/FusionSnake/commit/34e69f8cd37fb9390fc43ad5a0181c359d143a4a))
* prefer the longest survival in forced losses ([ffd8963](https://github.com/FusionStreak/FusionSnake/commit/ffd8963fc543e9d5a92bfcdfa16679b0e43fa160))
* resolve snake collisions simultaneously ([3633937](https://github.com/FusionStreak/FusionSnake/commit/36339374d951f592ed8e6507c213ec0d46e1242c))
* search real enemy replies with working alpha-beta ([3132738](https://github.com/FusionStreak/FusionSnake/commit/31327380b02ca6c1c0af198d92c9cba198034be0))

## [0.5.0](https://github.com/FusionStreak/FusionSnake/compare/v0.4.0...v0.5.0) (2026-11-18)


### ⚠ BREAKING CHANGES

* the root /, /start, /move and /end routes and /config/standard are removed. Each engine is now served under /<engine> (e.g. /standard/move, /standard/config); re-register the snake at https://<host>/standard.

### Features

* attribute stats and training data to engines ([ed5be25](https://github.com/FusionStreak/FusionSnake/commit/ed5be25df9ae98648cc9e55f3b7911c2aa22b203))
* define shared SnakeEngine contract ([1d89e18](https://github.com/FusionStreak/FusionSnake/commit/1d89e188cd14dd15f2e36dc30b61ce7ab39452e7))
* serve each engine as its own snake under /&lt;engine&gt; ([c653e44](https://github.com/FusionStreak/FusionSnake/commit/c653e4477324036c90da1ec20c7ded5bfe7221a3))


### Bug Fixes

* **deps:** bump actix-http to 3.21.3 for security advisories ([68c926e](https://github.com/FusionStreak/FusionSnake/commit/68c926e7d091d5337eb0d7a2c0f957258f338784))
* **models:** make fusion-models doctests compile ([be7ecd3](https://github.com/FusionStreak/FusionSnake/commit/be7ecd35a0b27074ea85e9cfb8038c79c5c23a75))

## [0.4.0](https://github.com/FusionStreak/FusionSnake/compare/v0.3.0...v0.4.0) (2026-11-10)


### Features

* refactor outcome handling with OutcomeRecord struct and simplify log_outcome method ([a5b1a1c](https://github.com/FusionStreak/FusionSnake/commit/a5b1a1c55d54b8834f8013e6836868ec966b36a4))

## [0.3.0](https://github.com/FusionStreak/FusionSnake/compare/v0.2.0...v0.3.0) (2026-10-06)


### Features

* Add async training data collector using SQLite ([c7ee0ac](https://github.com/FusionStreak/FusionSnake/commit/c7ee0ac7caf6406f176d5bdcb7f32338921d8518))
* Add CORS support and game stats endpoint to enhance API functionality ([9564713](https://github.com/FusionStreak/FusionSnake/commit/95647134ef67fe9af051dc94de6c9de107fa7f77))
* add Dockerfile for setting up FusionSnake Trainer environment ([720fe52](https://github.com/FusionStreak/FusionSnake/commit/720fe52caa41b5fcf116bde58c7226f0dfa5a63f))
* add entrypoint script for FusionSnake Trainer setup and scheduling ([669cb6a](https://github.com/FusionStreak/FusionSnake/commit/669cb6a029beb0fcdad89cd0fa48f72bfc48cb21))
* add error logging for failed config fetch in report generation ([69c1d4d](https://github.com/FusionStreak/FusionSnake/commit/69c1d4db73b3cc44a1a6866c2b74a51e776d13a4))
* add fast, compact board simulation for Battlesnake with movement and game rules ([563244b](https://github.com/FusionStreak/FusionSnake/commit/563244be81fb04572a4d9d0ad1d3361826439326))
* add GameSource enum with user agent detection and string representation ([bffcd6c](https://github.com/FusionStreak/FusionSnake/commit/bffcd6c2ac1cc56f32fde94555ddee5029d46cda))
* add GitHub Actions workflow for benchmarks ([7ea66b5](https://github.com/FusionStreak/FusionSnake/commit/7ea66b5df162283b6eb07ea3d444f7f7345325c5))
* Add GitHub Actions workflow for building and publishing Docker images ([f00dd3a](https://github.com/FusionStreak/FusionSnake/commit/f00dd3ae3ccee585f78995fcf738854b97f8820f))
* add GitHub Actions workflows for building and publishing FusionSnake and Trainer ([def05fd](https://github.com/FusionStreak/FusionSnake/commit/def05fd2ad0db7b9b7ef3ad69773f45b7be36466))
* add installation of libgomp for LightGBM support in Dockerfile ([6fc678f](https://github.com/FusionStreak/FusionSnake/commit/6fc678f525b545eebb0c85bc770e27b864ff851b))
* add lightgbm dependency to requirements for enhanced model training ([95d5819](https://github.com/FusionStreak/FusionSnake/commit/95d5819e23e673d0dd47a2cc9955d2ea85019d7f))
* Add logo image to README for improved branding ([fd04403](https://github.com/FusionStreak/FusionSnake/commit/fd04403ba5e412a7a66959319fafa2e38eb46556))
* add parameter schema for tunable heuristic values with specifications ([7d8dc3c](https://github.com/FusionStreak/FusionSnake/commit/7d8dc3cfe3805f5cfd35ea3f50f28cd0a5977b44))
* add periodic ML trainer trigger to invoke training every 24 hours ([ce0f259](https://github.com/FusionStreak/FusionSnake/commit/ce0f2596903747e5d55d825bf4e0bc0bbc2938e1))
* add requirements file for project dependencies ([260261a](https://github.com/FusionStreak/FusionSnake/commit/260261a767d2d2b0764fe7e5ef4c9741e0e18e4f))
* Add runtime-tunable heuristic parameters for move evaluation ([8bc1cfb](https://github.com/FusionStreak/FusionSnake/commit/8bc1cfb220f0763481f29ab3982eb025609303e0))
* add rustls-tls feature to reqwest dependency in Cargo.toml ([1d80c11](https://github.com/FusionStreak/FusionSnake/commit/1d80c115075afb07081681dec23292f8257b3fbb))
* add shared JSON logging configuration for the FusionSnake trainer ([c73ab6b](https://github.com/FusionStreak/FusionSnake/commit/c73ab6b958f077e923fb0c186449348d45007a74))
* add source column to outcomes table and migrate existing databases ([3e5bf58](https://github.com/FusionStreak/FusionSnake/commit/3e5bf586a476ed0d6972074a6eb983added5d863))
* add source field to ActiveGame struct for game origin tracking ([1921a47](https://github.com/FusionStreak/FusionSnake/commit/1921a47d58e722796c97a12b1dc23009b9a5e671))
* add source field to StatsHistoryRecord and OutcomeRecord for game origin tracking ([7498688](https://github.com/FusionStreak/FusionSnake/commit/749868866475d2d00a1aa1bc98812fdddaaada55))
* add surrogate model for predicting game-win probability using gradient boosting ([cb3c01e](https://github.com/FusionStreak/FusionSnake/commit/cb3c01ef5456d42b1c35096ce9b8d5d969c466f5))
* Add ToSchema derive for game object structs to enhance OpenAPI documentation ([88abcad](https://github.com/FusionStreak/FusionSnake/commit/88abcad139afa01e364482c986cd77100e96a6e1))
* add trainer service configuration to docker-compose ([ab50b59](https://github.com/FusionStreak/FusionSnake/commit/ab50b59862f3730faa72010f6d81119e06363fc7))
* add TRAINER_URL and TRAINER_PORT environment variables to docker-compose ([3d32117](https://github.com/FusionStreak/FusionSnake/commit/3d321178ce65c1b53d51a5ac00df8440f4423a39))
* add tunable flag to parameter specifications and implement functions for tunable specs and full parameter dictionary ([7a601b4](https://github.com/FusionStreak/FusionSnake/commit/7a601b4aa5a267587836989c61e5a50fdb13cdd9))
* Add typed API response structures for OpenAPI documentation ([0756928](https://github.com/FusionStreak/FusionSnake/commit/0756928633ce2ffe0359413b0c2902f0d47a8029))
* Add utoipa dependency for Actix integration ([2a5bdce](https://github.com/FusionStreak/FusionSnake/commit/2a5bdcebdb4b8058f7af2671ff492151fb3d42ca))
* add workspace resolver version to Cargo.toml ([2858b3f](https://github.com/FusionStreak/FusionSnake/commit/2858b3f9fa287bfa7c5d7d6b0cfc6be2b2700d87))
* adjust health threshold parameters to ensure valid Optuna sampling ([5a6c594](https://github.com/FusionStreak/FusionSnake/commit/5a6c5942cc769c52793987cee98c9ccfc940b0c1))
* enhance error handling for config persistence with detailed logging ([d28279e](https://github.com/FusionStreak/FusionSnake/commit/d28279e686c2ebd08414704594f69849370204a5))
* Enhance game tracking with active games management and food consumption metrics ([9105fba](https://github.com/FusionStreak/FusionSnake/commit/9105fba4b40e329777b6262a388d4255b9a4fdc7))
* enhance handle_start and handle_end to track game source from user agent ([3afb7f3](https://github.com/FusionStreak/FusionSnake/commit/3afb7f3786f277c25ffcab65b886491100899ddc))
* Enhance move decision logic with space scoring and detailed move features ([88921b2](https://github.com/FusionStreak/FusionSnake/commit/88921b270868a41d27124bdbb0c12120dc1a1479))
* Enhance security headers and OpenAPI documentation with API key support ([dfc6c7e](https://github.com/FusionStreak/FusionSnake/commit/dfc6c7e2ee3cbddba2b266b9ecccef4e9b89ca98))
* enhance trainer trigger logic with health check and initial training trigger ([f252a27](https://github.com/FusionStreak/FusionSnake/commit/f252a27c7126d8bb6d28f4a27f83950aaf32003a))
* Implement API-key authentication for protected endpoints ([fb9b697](https://github.com/FusionStreak/FusionSnake/commit/fb9b69755b4745792a8dd19da9abcc34cf4139f8))
* implement Bayesian optimizer using Optuna for heuristic parameter tuning ([1d7bbbd](https://github.com/FusionStreak/FusionSnake/commit/1d7bbbdda459a2d237eb6a63a8a71f2eccd1a040))
* implement data loader for fetching training data from Battlesnake API ([093c817](https://github.com/FusionStreak/FusionSnake/commit/093c8170456bf0f747e807a2268a6e065994abe7))
* Implement GameStats structure for tracking game performance metrics ([5864200](https://github.com/FusionStreak/FusionSnake/commit/586420010ee34ecdd6e91c8837a4c359beddc34b))
* implement HTTP trigger server with /train and /health endpoints ([133e099](https://github.com/FusionStreak/FusionSnake/commit/133e09969da44026626b998338aa2c0a138c0106))
* implement iterative-deepening minimax search with alpha-beta pruning ([8fd7ee5](https://github.com/FusionStreak/FusionSnake/commit/8fd7ee5bf3ab1d27c71bb51225dc37794d3992d4))
* implement LoggedJson extractor for enhanced request logging and error handling ([3594b06](https://github.com/FusionStreak/FusionSnake/commit/3594b067a74fe4bd8eb7c3ca273684b86436d93a))
* implement main training pipeline for FusionSnake ML Trainer ([cc1d2d1](https://github.com/FusionStreak/FusionSnake/commit/cc1d2d12330b750f7f8a72e324fab0ad6efa03f3))
* implement PDF report generator for daily training runs ([d02045b](https://github.com/FusionStreak/FusionSnake/commit/d02045bebd61ffb5676870ec0a37032b7a40002b))
* Implement SQLite database layer with async support and migration from JSON stats ([58c5446](https://github.com/FusionStreak/FusionSnake/commit/58c5446bb4458a670e5ec341b5286f7845e1b025))
* implement static board evaluation for Battlesnake with scoring based on game state ([9da55b9](https://github.com/FusionStreak/FusionSnake/commit/9da55b9299a7993bfb856364061313f995d5d6c9))
* include source parameter in log_outcome for game origin tracking ([06a74fe](https://github.com/FusionStreak/FusionSnake/commit/06a74fec12308b134e0cc34cb86de0a35cebb57c))
* move `fusionsnake` code into `./fusionsnake` ([ea2e4f1](https://github.com/FusionStreak/FusionSnake/commit/ea2e4f13fdcd5d1ff4f8b2f9814017511883faca))
* persist default heuristic parameters on creation if no file exists ([649d85a](https://github.com/FusionStreak/FusionSnake/commit/649d85a1deafa1c0fb89be52bbab2aeeaf7363d4))
* re-add Dockerfile for building the FusionSnake application ([1a3450b](https://github.com/FusionStreak/FusionSnake/commit/1a3450bd67cff593590ef60bf814113c11d6cce9))
* Refactor end function to return game outcome and simplify handle_end logic ([0e07ecf](https://github.com/FusionStreak/FusionSnake/commit/0e07ecf844c383167ec9efd6f4edb1b3c6b4eeb9))
* Refactor stats handling to use SQLite and add training data endpoints ([8edfc5a](https://github.com/FusionStreak/FusionSnake/commit/8edfc5acdbf859d814cdd64fa4fb1f9743fb26a7))
* Refactor stats retrieval to use typed responses and improve error handling ([4f4c97b](https://github.com/FusionStreak/FusionSnake/commit/4f4c97bf604e84f617c83e69eb291d30533929ec))
* Remove API key requirement from stats history endpoint ([9ca0e3b](https://github.com/FusionStreak/FusionSnake/commit/9ca0e3b05a12d3256823936f5240f3059046dbf2))
* Remove Clippy CI workflow from GitHub Actions ([51f0389](https://github.com/FusionStreak/FusionSnake/commit/51f0389b8070aa32351f0d9b5d5128e7a889f6d3))
* remove outdated update script ([459f0d7](https://github.com/FusionStreak/FusionSnake/commit/459f0d72894caafbd6a904b5056ae92e63e286ff))
* switch from GradientBoostingClassifier to LightGBM for improved model training and evaluation ([aecfa24](https://github.com/FusionStreak/FusionSnake/commit/aecfa24bb1191de27d89f6977ac852213671fd55))
* update .gitignore to include Python cache files ([cc77bd9](https://github.com/FusionStreak/FusionSnake/commit/cc77bd96afab4f76b2e86869b1ca711c6f4b86fb))
* update Battlesnake appearance and version in info response ([0e8f3ad](https://github.com/FusionStreak/FusionSnake/commit/0e8f3ad1ada117026db33ce7cce341561474f4ec))
* update Bayesian optimiser to use counterfactual agreement-rate objective for improved scoring ([f606ee3](https://github.com/FusionStreak/FusionSnake/commit/f606ee3eede439938a15f44570e4c4dae6515f41))
* update Docker image to use rust:1-slim for consistency ([85113fa](https://github.com/FusionStreak/FusionSnake/commit/85113fa7fba044e321f67a73d67466d83fc97c5b))
* update heuristic parameters for move evaluation with new weights and search parameters ([b19feea](https://github.com/FusionStreak/FusionSnake/commit/b19feeaa451c043a5dab6aa60af30eabd0c70d4d))
* Update info and get_move functions to use typed response structures ([a490f25](https://github.com/FusionStreak/FusionSnake/commit/a490f25e2e1defe763e3a4ad90cfab65dde54cce))
* update report generation to reflect holdout metrics and adjust Optuna plot labels ([e7c81b7](https://github.com/FusionStreak/FusionSnake/commit/e7c81b718b4be1210288063803dc68165e2ae93d))
* update requirements to include flask and python-json-logger ([e4f8621](https://github.com/FusionStreak/FusionSnake/commit/e4f862101c93aeca5dd3a3f120d8a078b773b74b))
* update reqwest dependency to version 0.13 with JSON support ([c72555f](https://github.com/FusionStreak/FusionSnake/commit/c72555f42aa3155fdcb07446d948a273c5f80c9c))
* update Rust image version and add Python features to devcontainer ([9ac09d9](https://github.com/FusionStreak/FusionSnake/commit/9ac09d98539b53a2c3cad86ecb6e329589c6ea8a))
* update training logging for surrogate model and optimise step with counterfactual objective ([68e0c0e](https://github.com/FusionStreak/FusionSnake/commit/68e0c0eda8990060591456cc554d3711211ca0bf))


### Bug Fixes

* Add /data to .gitignore to prevent data directory from being tracked ([6a41b88](https://github.com/FusionStreak/FusionSnake/commit/6a41b888e733852116bbb2370bd8949f82eebad7))
* add #[must_use] attributes to methods in Direction, SimSnake, and SimBoard structs ([85c4083](https://github.com/FusionStreak/FusionSnake/commit/85c4083fbe9b0c843001b23b05bcaeca2fbd4a73))
* add missing #[allow(dead_code)] attributes and simplify make_board call in late_game_11x11 function ([b2baa38](https://github.com/FusionStreak/FusionSnake/commit/b2baa38c504511fee99ef07e088971202cb50450))
* add workflow_dispatch trigger to benchmarks workflow ([7659bb6](https://github.com/FusionStreak/FusionSnake/commit/7659bb6047339166e53fe95d5c9986c48d9227c7))
* **ci:** use github token for release-please ([de09b94](https://github.com/FusionStreak/FusionSnake/commit/de09b9468b8d4f3e5c7db3a5f29f22791fa0695b))
* Correct image name in Docker Compose for consistency ([157d3aa](https://github.com/FusionStreak/FusionSnake/commit/157d3aa5ea6241b25232ea2d76652dd1fc4b45d9))
* Ensure game stats are persisted across restarts by adding data volume ([8ba3c03](https://github.com/FusionStreak/FusionSnake/commit/8ba3c031eb9826821d74926dbbaa83a458b39395))
* Improve documentation clarity and address Clippy warnings ([6c2bce7](https://github.com/FusionStreak/FusionSnake/commit/6c2bce7f493e4944dc52102a74f3acc8785fc9bb))
* remove push trigger from benchmarks workflow to streamline execution ([74f3246](https://github.com/FusionStreak/FusionSnake/commit/74f3246cabd5d37602c3a9fe9efe305fee8c7235))
* remove redundant import of optuna in generate_report function ([855f535](https://github.com/FusionStreak/FusionSnake/commit/855f5356d32531107ae6a62bfc92a0b90dd79b01))
* simplify distance calculation in Coord struct using abs_diff ([d0cd639](https://github.com/FusionStreak/FusionSnake/commit/d0cd63978fc599fa892ec0f78ef9fd885f6fa10d))
* update benchmark output format to use bencher and adjust output file name ([12c0508](https://github.com/FusionStreak/FusionSnake/commit/12c05088ba9233522b53a4e6b92949e28c102790))
* update benchmark workflow to output results in JSON format and streamline permissions ([a686dd2](https://github.com/FusionStreak/FusionSnake/commit/a686dd22aef7d039f08a8c67e2dc6a0fdd922617))
* update clippy lints configuration for better clarity ([89c8fa7](https://github.com/FusionStreak/FusionSnake/commit/89c8fa7d6530405f1e4c57b9f2f950d1c626a33c))
* Update Docker Compose to use pre-built image instead of build context ([cf25eb5](https://github.com/FusionStreak/FusionSnake/commit/cf25eb5f7ecb46b0ed8284aff1375ab737387ac6))
* update report title format in TrainingReport class ([7a8fb0c](https://github.com/FusionStreak/FusionSnake/commit/7a8fb0c920d5ac5a2bd61e4b2af1a70d9adf0ebd))
* update reqwest dependency to disable default features and allow needless_for_each lint ([af05644](https://github.com/FusionStreak/FusionSnake/commit/af0564481d683e71e448af86f9f4e55803e77f3a))
* update workflow paths to use 'src/**' instead of 'fusionsnake/**' ([d7564b6](https://github.com/FusionStreak/FusionSnake/commit/d7564b667dba42ca29c237a07fdc04c0ced9be2f))
* use pattern matching to handle queue pop in voronoi_area function ([92165b6](https://github.com/FusionStreak/FusionSnake/commit/92165b6077f3c858804aae4928689d90ad3ae035))

## [Unreleased]

- Release automation and CI hardening for Dependabot updates, versioning, and dependency auditing.

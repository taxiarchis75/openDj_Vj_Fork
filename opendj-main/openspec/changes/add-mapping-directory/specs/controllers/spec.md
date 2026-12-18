## ADDED Requirements

### Requirement: Community mapping directory
opendj.app's Gear page SHALL be the directory of controller mappings: each gear entry SHALL show its number of community mappings and their rating, and each controller's page SHALL list its official mapping first and community mappings after it. Signed-in users SHALL be able to submit a mapping with a short description; the site SHALL validate the file against the open mapping spec before it is published and SHALL show the submitter the validation report. A mapping that carries JavaScript SHALL appear only after a maintainer has reviewed it, and its page SHALL say it contains a script.

#### Scenario: Invalid file
- **WHEN** a user submits a mapping that fails the schema
- **THEN** the site shows the errors and nothing is published

#### Scenario: Declarative mapping
- **WHEN** a user submits a valid mapping with only bindings, openDJscript lines and modifiers
- **THEN** it appears on the controller's page under the official mapping, with a Download button

### Requirement: Ratings, reports and comments
Signed-in users SHALL be able to rate a community mapping from 1 to 5 stars (one rating per user, changeable), add a "works for me" report naming their controller and openDJ version, and comment. Anyone SHALL be able to flag a mapping or comment for maintainers to review.

#### Scenario: Sorting
- **WHEN** a controller has several community mappings
- **THEN** they are listed by rating, with recent "works for me" reports shown on each

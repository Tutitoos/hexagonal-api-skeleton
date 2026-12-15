// Package sql embeds the schema migrations (golang-migrate format).
package sql

import "embed"

// Migrations holds the *.up.sql / *.down.sql files.
//
//go:embed migrations/*.sql
var Migrations embed.FS

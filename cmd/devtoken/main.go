// Command devtoken prints a signed JWT for local development and manual testing.
//
//	APP_JWTSECRET=... go run ./cmd/devtoken -sub <uuid> -roles admin,author
//
// With APP_ENV=local and no APP_JWTSECRET it uses the same insecure dev secret as the API.
package main

import (
	"flag"
	"fmt"
	"os"
	"strings"
	"time"

	"github.com/kelseyhightower/envconfig"

	"github.com/example/hexagonal-api-skeleton/cmd/api/bootstrap"
	platformjwt "github.com/example/hexagonal-api-skeleton/internal/platform/auth/jwt"
	"github.com/example/hexagonal-api-skeleton/kit/auth"
)

func main() {
	sub := flag.String("sub", "", "token subject (for authors: the author uuid)")
	roles := flag.String("roles", "", "comma separated roles: admin,author")
	ttl := flag.Duration("ttl", time.Hour, "token lifetime")
	flag.Parse()

	var cfg bootstrap.Config
	if err := envconfig.Process("APP", &cfg); err != nil {
		fail(err)
	}
	jwtCfg, err := cfg.JWTConfig()
	if err != nil {
		fail(err)
	}
	var rs []string
	if *roles != "" {
		rs = strings.Split(*roles, ",")
	}
	token, err := platformjwt.Issue(jwtCfg, auth.Principal{Subject: *sub, Roles: rs}, *ttl)
	if err != nil {
		fail(err)
	}
	fmt.Println(token)
}

func fail(err error) {
	fmt.Fprintln(os.Stderr, err)
	os.Exit(1)
}

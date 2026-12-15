package postgres

import (
	"context"
	"errors"
	"fmt"
	"time"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgxpool"

	mooc "github.com/example/hexagonal-api-skeleton/internal"
	"github.com/example/hexagonal-api-skeleton/internal/finding"
)

type courseRow struct {
	ID       string `db:"id"`
	Name     string `db:"name"`
	Duration string `db:"duration"`
	AuthorID string `db:"author_id"`
}

func (r courseRow) toResponse() finding.CourseResponse {
	return finding.CourseResponse{ID: r.ID, Name: r.Name, Duration: r.Duration, AuthorID: r.AuthorID}
}

// CourseReader is the PostgreSQL finding.CourseReader.
type CourseReader struct {
	pool      *pgxpool.Pool
	dbTimeout time.Duration
}

// NewCourseReader builds a CourseReader.
func NewCourseReader(pool *pgxpool.Pool, dbTimeout time.Duration) *CourseReader {
	return &CourseReader{pool: pool, dbTimeout: dbTimeout}
}

// ByID implements finding.CourseReader.
func (r *CourseReader) ByID(ctx context.Context, id string) (finding.CourseResponse, error) {
	ctx, cancel := context.WithTimeout(ctx, r.dbTimeout)
	defer cancel()

	rows, err := exec(ctx, r.pool).Query(ctx,
		`SELECT id::text AS id, name, duration, author_id::text AS author_id FROM courses WHERE id = $1`, id)
	if err != nil {
		return finding.CourseResponse{}, fmt.Errorf("find course: %w", err)
	}
	row, err := pgx.CollectOneRow(rows, pgx.RowToStructByName[courseRow])
	if errors.Is(err, pgx.ErrNoRows) {
		return finding.CourseResponse{}, mooc.ErrCourseNotFound
	}
	if err != nil {
		return finding.CourseResponse{}, fmt.Errorf("find course: %w", err)
	}
	return row.toResponse(), nil
}

// Page implements finding.CourseReader with keyset pagination on id.
func (r *CourseReader) Page(ctx context.Context, after string, limit int) ([]finding.CourseResponse, error) {
	ctx, cancel := context.WithTimeout(ctx, r.dbTimeout)
	defer cancel()

	var afterArg *string
	if after != "" {
		afterArg = &after
	}
	rows, err := exec(ctx, r.pool).Query(ctx,
		`SELECT id::text AS id, name, duration, author_id::text AS author_id
		   FROM courses
		  WHERE ($1::uuid IS NULL OR id > $1::uuid)
		  ORDER BY id
		  LIMIT $2`, afterArg, limit)
	if err != nil {
		return nil, fmt.Errorf("list courses: %w", err)
	}
	collected, err := pgx.CollectRows(rows, pgx.RowToStructByName[courseRow])
	if err != nil {
		return nil, fmt.Errorf("list courses: %w", err)
	}
	out := make([]finding.CourseResponse, len(collected))
	for i, c := range collected {
		out[i] = c.toResponse()
	}
	return out, nil
}

type authorRow struct {
	ID   string `db:"id"`
	Name string `db:"name"`
}

// AuthorReader is the PostgreSQL finding.AuthorReader.
type AuthorReader struct {
	pool      *pgxpool.Pool
	dbTimeout time.Duration
}

// NewAuthorReader builds an AuthorReader.
func NewAuthorReader(pool *pgxpool.Pool, dbTimeout time.Duration) *AuthorReader {
	return &AuthorReader{pool: pool, dbTimeout: dbTimeout}
}

// ByIDs implements finding.AuthorReader with a single batched query.
func (r *AuthorReader) ByIDs(ctx context.Context, ids []string) ([]finding.AuthorResponse, error) {
	ctx, cancel := context.WithTimeout(ctx, r.dbTimeout)
	defer cancel()

	rows, err := exec(ctx, r.pool).Query(ctx,
		`SELECT id::text AS id, name FROM authors WHERE id = ANY($1::uuid[])`, ids)
	if err != nil {
		return nil, fmt.Errorf("find authors: %w", err)
	}
	collected, err := pgx.CollectRows(rows, pgx.RowToStructByName[authorRow])
	if err != nil {
		return nil, fmt.Errorf("find authors: %w", err)
	}
	out := make([]finding.AuthorResponse, len(collected))
	for i, a := range collected {
		out[i] = finding.AuthorResponse{ID: a.ID, Name: a.Name}
	}
	return out, nil
}

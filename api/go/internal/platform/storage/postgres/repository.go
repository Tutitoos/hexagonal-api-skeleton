package postgres

import (
	"context"
	"fmt"
	"time"

	"github.com/jackc/pgx/v5/pgxpool"

	mooc "github.com/example/hexagonal-api-skeleton/internal"
)

// CourseRepository is the PostgreSQL mooc.CourseRepository.
type CourseRepository struct {
	pool      *pgxpool.Pool
	dbTimeout time.Duration
}

// NewCourseRepository builds a CourseRepository.
func NewCourseRepository(pool *pgxpool.Pool, dbTimeout time.Duration) *CourseRepository {
	return &CourseRepository{pool: pool, dbTimeout: dbTimeout}
}

// Save implements mooc.CourseRepository.
func (r *CourseRepository) Save(ctx context.Context, c mooc.Course) error {
	ctx, cancel := context.WithTimeout(ctx, r.dbTimeout)
	defer cancel()

	_, err := exec(ctx, r.pool).Exec(ctx,
		`INSERT INTO courses (id, name, duration, author_id) VALUES ($1, $2, $3, $4)`,
		c.ID().String(), c.Name().String(), c.Duration().String(), c.AuthorID().String())
	if err != nil {
		code, constraint := pgCode(err)
		switch {
		case code == pgUniqueViolation:
			return mooc.ErrCourseAlreadyExists
		case code == pgForeignKeyViolation && constraint == "courses_author_id_fkey":
			return mooc.ErrAuthorNotFound
		}
		return fmt.Errorf("save course: %w", err)
	}
	return nil
}

// AuthorRepository is the PostgreSQL mooc.AuthorRepository.
type AuthorRepository struct {
	pool      *pgxpool.Pool
	dbTimeout time.Duration
}

// NewAuthorRepository builds an AuthorRepository.
func NewAuthorRepository(pool *pgxpool.Pool, dbTimeout time.Duration) *AuthorRepository {
	return &AuthorRepository{pool: pool, dbTimeout: dbTimeout}
}

// Save implements mooc.AuthorRepository.
func (r *AuthorRepository) Save(ctx context.Context, a mooc.Author) error {
	ctx, cancel := context.WithTimeout(ctx, r.dbTimeout)
	defer cancel()

	_, err := exec(ctx, r.pool).Exec(ctx,
		`INSERT INTO authors (id, name) VALUES ($1, $2)`, a.ID().String(), a.Name().String())
	if err != nil {
		if code, _ := pgCode(err); code == pgUniqueViolation {
			return mooc.ErrAuthorAlreadyExists
		}
		return fmt.Errorf("save author: %w", err)
	}
	return nil
}

package postgres_test

import (
	"context"
	"errors"
	"flag"
	"io"
	"log/slog"
	"os"
	"strings"
	"sync"
	"testing"
	"time"

	"github.com/google/uuid"
	"github.com/jackc/pgx/v5/pgxpool"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
	"github.com/testcontainers/testcontainers-go"
	tcpostgres "github.com/testcontainers/testcontainers-go/modules/postgres"

	mooc "github.com/example/hexagonal-api-skeleton/internal"
	"github.com/example/hexagonal-api-skeleton/internal/finding"
	"github.com/example/hexagonal-api-skeleton/internal/platform/bus/inmemory"
	"github.com/example/hexagonal-api-skeleton/internal/platform/storage/postgres"
	"github.com/example/hexagonal-api-skeleton/internal/platform/telemetry"
	"github.com/example/hexagonal-api-skeleton/kit/event"
)

var (
	pool *pgxpool.Pool
	dsn  string
)

// TestMain starts one real PostgreSQL for the package and applies the embedded migrations.
func TestMain(m *testing.M) {
	flag.Parse()
	if testing.Short() {
		os.Exit(m.Run())
	}
	ctx := context.Background()

	ctr, err := tcpostgres.Run(ctx, "postgres:17-alpine",
		tcpostgres.WithDatabase("app"), tcpostgres.WithUsername("app"), tcpostgres.WithPassword("app"),
		tcpostgres.BasicWaitStrategies())
	if err != nil {
		panic("start postgres container (is Docker running?): " + err.Error())
	}
	var err2 error
	if dsn, err2 = ctr.ConnectionString(ctx, "sslmode=disable"); err2 != nil {
		panic(err2)
	}
	if err := postgres.Migrate(strings.Replace(dsn, "postgres://", "pgx5://", 1)); err != nil {
		panic(err)
	}
	if pool, err = pgxpool.New(ctx, dsn); err != nil {
		panic(err)
	}

	code := m.Run()
	pool.Close()
	_ = testcontainers.TerminateContainer(ctr)
	os.Exit(code)
}

func setup(t *testing.T) context.Context {
	t.Helper()
	if testing.Short() {
		t.Skip("integration test: needs Docker")
	}
	_, err := pool.Exec(context.Background(), `TRUNCATE outbox, courses, authors`)
	require.NoError(t, err)
	return context.Background()
}

func newAuthor(t *testing.T, ctx context.Context, name string) mooc.Author {
	t.Helper()
	a, err := mooc.NewAuthor(uuid.NewString(), name)
	require.NoError(t, err)
	require.NoError(t, postgres.NewAuthorRepository(pool, time.Second).Save(ctx, a))
	return a
}

func newCourse(t *testing.T, authorID mooc.AuthorID) mooc.Course {
	t.Helper()
	c, err := mooc.NewCourse(uuid.NewString(), "Go", "10h", authorID.String())
	require.NoError(t, err)
	return c
}

func TestRepositories_TranslateConstraintViolations(t *testing.T) {
	ctx := setup(t)
	authors := postgres.NewAuthorRepository(pool, time.Second)
	courses := postgres.NewCourseRepository(pool, time.Second)
	author := newAuthor(t, ctx, "Ann")

	course := newCourse(t, author.ID())
	require.NoError(t, courses.Save(ctx, course))

	assert.ErrorIs(t, courses.Save(ctx, course), mooc.ErrCourseAlreadyExists)
	assert.ErrorIs(t, authors.Save(ctx, author), mooc.ErrAuthorAlreadyExists)

	orphan, err := mooc.NewCourse(uuid.NewString(), "Go", "10h", uuid.NewString())
	require.NoError(t, err)
	assert.ErrorIs(t, courses.Save(ctx, orphan), mooc.ErrAuthorNotFound)
}

func TestCourseReader(t *testing.T) {
	ctx := setup(t)
	author := newAuthor(t, ctx, "Ann")
	repo := postgres.NewCourseRepository(pool, time.Second)
	reader := postgres.NewCourseReader(pool, time.Second)

	var ids []string
	for range 5 {
		c := newCourse(t, author.ID())
		require.NoError(t, repo.Save(ctx, c))
		ids = append(ids, c.ID().String())
	}

	t.Run("by id", func(t *testing.T) {
		got, err := reader.ByID(ctx, ids[0])
		require.NoError(t, err)
		assert.Equal(t, finding.CourseResponse{ID: ids[0], Name: "Go", Duration: "10h", AuthorID: author.ID().String()}, got)
	})

	t.Run("missing id is a domain error", func(t *testing.T) {
		_, err := reader.ByID(ctx, uuid.NewString())
		assert.ErrorIs(t, err, mooc.ErrCourseNotFound)
	})

	t.Run("keyset pages cover every row once, in order", func(t *testing.T) {
		var seen []string
		after := ""
		for {
			page, err := reader.Page(ctx, after, 2)
			require.NoError(t, err)
			if len(page) == 0 {
				break
			}
			for _, c := range page {
				seen = append(seen, c.ID)
			}
			after = page[len(page)-1].ID
		}
		assert.Len(t, seen, 5)
		assert.IsIncreasing(t, seen)
	})
}

func TestAuthorReader_ByIDsIsOneBatch(t *testing.T) {
	ctx := setup(t)
	a, b := newAuthor(t, ctx, "Ann"), newAuthor(t, ctx, "Bob")

	got, err := postgres.NewAuthorReader(pool, time.Second).ByIDs(ctx, []string{a.ID().String(), b.ID().String(), uuid.NewString()})

	require.NoError(t, err)
	assert.Len(t, got, 2, "unknown ids are simply absent")
}

func TestTxManager_RollsBackAggregateAndEventsTogether(t *testing.T) {
	ctx := setup(t)
	author := newAuthor(t, ctx, "Ann")
	course := newCourse(t, author.ID())
	tx := postgres.NewTxManager(pool)
	repo := postgres.NewCourseRepository(pool, time.Second)
	outbox := postgres.NewOutbox(pool, time.Second, telemetry.Noop())
	boom := errors.New("boom")

	err := tx.Do(ctx, func(ctx context.Context) error {
		require.NoError(t, repo.Save(ctx, course))
		require.NoError(t, outbox.Publish(ctx, course.PullEvents()))
		return boom
	})

	require.ErrorIs(t, err, boom)
	var courses, events int
	require.NoError(t, pool.QueryRow(ctx, `SELECT count(*) FROM courses`).Scan(&courses))
	require.NoError(t, pool.QueryRow(ctx, `SELECT count(*) FROM outbox`).Scan(&events))
	assert.Zero(t, courses, "course must roll back")
	assert.Zero(t, events, "event must roll back with it")
}

type recorder struct {
	mu   sync.Mutex
	seen []event.Event
	err  error
}

func (r *recorder) Handle(_ context.Context, e event.Event) error {
	r.mu.Lock()
	defer r.mu.Unlock()
	if r.err != nil {
		return r.err
	}
	r.seen = append(r.seen, e)
	return nil
}

func TestRelay_DeliversCommittedEventsAtLeastOnce(t *testing.T) {
	ctx := setup(t)
	author := newAuthor(t, ctx, "Ann")
	course := newCourse(t, author.ID())
	tx := postgres.NewTxManager(pool)
	require.NoError(t, tx.Do(ctx, func(ctx context.Context) error {
		if err := postgres.NewCourseRepository(pool, time.Second).Save(ctx, course); err != nil {
			return err
		}
		return postgres.NewOutbox(pool, time.Second, telemetry.Noop()).Publish(ctx, course.PullEvents())
	}))

	rec := &recorder{err: errors.New("subscriber down")}
	bus := inmemory.NewEventBus()
	bus.Subscribe(mooc.CourseCreatedEventType, rec)
	relay, err := postgres.NewRelay(pool, bus, map[event.Type]postgres.Decoder{
		mooc.CourseCreatedEventType: postgres.JSONDecoder[mooc.CourseCreatedEvent](),
	}, time.Hour, telemetry.Noop(), slog.New(slog.NewTextHandler(io.Discard, nil)))
	require.NoError(t, err)

	n, err := relay.Drain(ctx)
	require.Error(t, err, "a failing subscriber must surface")
	assert.Zero(t, n)

	rec.err = nil // subscriber recovers: the same event is delivered again
	n, err = relay.Drain(ctx)
	require.NoError(t, err)
	assert.Equal(t, 1, n)
	require.Len(t, rec.seen, 1)
	created, ok := rec.seen[0].(mooc.CourseCreatedEvent)
	require.True(t, ok, "decoder must rebuild the concrete event type")
	assert.Equal(t, course.ID().String(), created.CourseID)

	n, err = relay.Drain(ctx)
	require.NoError(t, err)
	assert.Zero(t, n, "published events are not delivered again")
}

package creating_test

import (
	"context"
	"errors"
	"testing"

	"github.com/google/uuid"
	"github.com/stretchr/testify/mock"
	"github.com/stretchr/testify/require"

	mooc "github.com/example/hexagonal-api-skeleton/internal"
	"github.com/example/hexagonal-api-skeleton/internal/creating"
	"github.com/example/hexagonal-api-skeleton/internal/platform/storage/storagemocks"
	"github.com/example/hexagonal-api-skeleton/kit/event"
	"github.com/example/hexagonal-api-skeleton/kit/event/eventmocks"
	"github.com/example/hexagonal-api-skeleton/kit/transaction/transactionmocks"
)

func passthroughTx(t *testing.T) *transactionmocks.Transactor {
	tx := transactionmocks.NewTransactor(t)
	tx.On("Do", mock.Anything, mock.Anything).Return(
		func(ctx context.Context, fn func(context.Context) error) error { return fn(ctx) },
	)
	return tx
}

func TestCourseService_CreateCourse(t *testing.T) {
	id, authorID := uuid.NewString(), uuid.NewString()
	errDB := errors.New("db down")

	tests := []struct {
		name      string
		id        string
		saveErr   error
		wantSave  bool
		wantEvent bool
		wantErr   error
	}{
		{name: "saves and publishes", id: id, wantSave: true, wantEvent: true},
		{name: "invalid input touches nothing", id: "bad", wantErr: mooc.ErrInvalidCourseID},
		{name: "save error does not publish", id: id, saveErr: errDB, wantSave: true, wantErr: errDB},
		{name: "unknown author", id: id, saveErr: mooc.ErrAuthorNotFound, wantSave: true, wantErr: mooc.ErrAuthorNotFound},
	}
	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			repo := storagemocks.NewCourseRepository(t)
			publisher := eventmocks.NewPublisher(t)
			tx := transactionmocks.NewTransactor(t)

			if tt.wantSave || tt.wantEvent {
				tx = passthroughTx(t)
			}
			if tt.wantSave {
				repo.On("Save", mock.Anything, mock.AnythingOfType("mooc.Course")).Return(tt.saveErr)
			}
			if tt.wantEvent {
				publisher.On("Publish", mock.Anything, mock.MatchedBy(func(evts []event.Event) bool {
					return len(evts) == 1 && evts[0].Type() == mooc.CourseCreatedEventType
				})).Return(nil)
			}

			err := creating.NewCourseService(repo, publisher, tx).CreateCourse(context.Background(), tt.id, "Go", "10h", authorID)

			if tt.wantErr != nil {
				require.ErrorIs(t, err, tt.wantErr)
				return
			}
			require.NoError(t, err)
		})
	}
}

package creating_test

import (
	"context"
	"testing"

	"github.com/google/uuid"
	"github.com/stretchr/testify/mock"
	"github.com/stretchr/testify/require"

	"github.com/example/hexagonal-api-skeleton/internal/creating"
	"github.com/example/hexagonal-api-skeleton/internal/platform/storage/storagemocks"
	"github.com/example/hexagonal-api-skeleton/kit/auth"
	"github.com/example/hexagonal-api-skeleton/kit/event/eventmocks"
	"github.com/example/hexagonal-api-skeleton/kit/transaction/transactionmocks"
)

func TestCourseCommandHandler_Authorization(t *testing.T) {
	authorID, otherAuthor := uuid.NewString(), uuid.NewString()
	as := func(sub string, roles ...string) context.Context {
		return auth.WithPrincipal(context.Background(), auth.Principal{Subject: sub, Roles: roles})
	}

	tests := []struct {
		name    string
		ctx     context.Context
		allowed bool
		wantErr error
	}{
		{"anonymous", context.Background(), false, auth.ErrUnauthenticated},
		{"principal without subject", auth.WithPrincipal(context.Background(), auth.Principal{Roles: []string{auth.RoleAdmin}}), false, auth.ErrUnauthenticated},
		{"authenticated without role", as(authorID), false, auth.ErrForbidden},
		{"author for someone else", as(otherAuthor, auth.RoleAuthor), false, auth.ErrForbidden},
		{"author for themselves", as(authorID, auth.RoleAuthor), true, nil},
		{"author id case does not matter", as(upper(authorID), auth.RoleAuthor), true, nil},
		{"admin for anyone", as(uuid.NewString(), auth.RoleAdmin), true, nil},
	}
	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			// Mocks have no expectations unless allowed: a denied command must not reach repository, outbox or transaction.
			repo := storagemocks.NewCourseRepository(t)
			publisher := eventmocks.NewPublisher(t)
			tx := transactionmocks.NewTransactor(t)
			if tt.allowed {
				tx = passthroughTx(t)
				repo.On("Save", mock.Anything, mock.Anything).Return(nil)
				publisher.On("Publish", mock.Anything, mock.Anything).Return(nil)
			}
			h := creating.NewCourseCommandHandler(creating.NewCourseService(repo, publisher, tx))

			err := h.Handle(tt.ctx, creating.NewCourseCommand(uuid.NewString(), "Go", "10h", authorID))

			if tt.wantErr != nil {
				require.ErrorIs(t, err, tt.wantErr)
				return
			}
			require.NoError(t, err)
		})
	}
}

func upper(s string) string {
	b := []byte(s)
	for i, c := range b {
		if c >= 'a' && c <= 'f' {
			b[i] = c - 32
		}
	}
	return string(b)
}

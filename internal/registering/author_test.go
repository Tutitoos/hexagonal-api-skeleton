package registering_test

import (
	"context"
	"testing"

	"github.com/google/uuid"
	"github.com/stretchr/testify/mock"
	"github.com/stretchr/testify/require"

	"github.com/example/hexagonal-api-skeleton/internal/platform/storage/storagemocks"
	"github.com/example/hexagonal-api-skeleton/internal/registering"
	"github.com/example/hexagonal-api-skeleton/kit/auth"
)

func TestAuthorCommandHandler_OnlyAdminsRegisterAuthors(t *testing.T) {
	as := func(roles ...string) context.Context {
		return auth.WithPrincipal(context.Background(), auth.Principal{Subject: uuid.NewString(), Roles: roles})
	}
	tests := []struct {
		name    string
		ctx     context.Context
		wantErr error
	}{
		{"anonymous", context.Background(), auth.ErrUnauthenticated},
		{"author", as(auth.RoleAuthor), auth.ErrForbidden},
		{"admin", as(auth.RoleAdmin), nil},
	}
	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			repo := storagemocks.NewAuthorRepository(t) // denied callers must not reach it
			if tt.wantErr == nil {
				repo.On("Save", mock.Anything, mock.Anything).Return(nil)
			}
			h := registering.NewAuthorCommandHandler(registering.NewAuthorService(repo))

			err := h.Handle(tt.ctx, registering.NewAuthorCommand(uuid.NewString(), "Ann"))

			if tt.wantErr != nil {
				require.ErrorIs(t, err, tt.wantErr)
				return
			}
			require.NoError(t, err)
		})
	}
}

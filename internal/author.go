package mooc

import "context"

// AuthorID is the author identifier value object.
type AuthorID struct{ value string }

// NewAuthorID validates and builds an AuthorID.
func NewAuthorID(value string) (AuthorID, error) {
	v, err := parseUUID(value, ErrInvalidAuthorID)
	return AuthorID{v}, err
}

func (id AuthorID) String() string { return id.value }

// AuthorName is the author name value object.
type AuthorName struct{ value string }

// NewAuthorName validates and builds an AuthorName.
func NewAuthorName(value string) (AuthorName, error) {
	v, err := nonEmpty(value, ErrEmptyAuthorName)
	return AuthorName{v}, err
}

func (n AuthorName) String() string { return n.value }

// Author is the aggregate root of a course author.
type Author struct {
	id   AuthorID
	name AuthorName
}

// NewAuthor builds a valid Author.
func NewAuthor(id, name string) (Author, error) {
	idVO, err := NewAuthorID(id)
	if err != nil {
		return Author{}, err
	}
	nameVO, err := NewAuthorName(name)
	if err != nil {
		return Author{}, err
	}
	return Author{id: idVO, name: nameVO}, nil
}

// ID returns the author id.
func (a Author) ID() AuthorID { return a.id }

// Name returns the author name.
func (a Author) Name() AuthorName { return a.name }

// AuthorRepository is the write port of the Author aggregate.
type AuthorRepository interface {
	// Save persists a new author. Returns ErrAuthorAlreadyExists.
	Save(ctx context.Context, author Author) error
}

//go:generate go run github.com/vektra/mockery/v2 --case=snake --outpkg=storagemocks --output=platform/storage/storagemocks --name=AuthorRepository

//! A small library.
mod errors {
    use std::fmt;

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum LibraryError {
        BookNotFound(u32),
        AlreadyBorrowed { title: String, by: String },
        LimitReached(usize),
    }

    impl fmt::Display for LibraryError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                LibraryError::BookNotFound(id) => write!(f, "book #{} not found", id),
                LibraryError::AlreadyBorrowed { title, by } => {
                    write!(f, "'{}' is already borrowed by {}", title, by)
                }
                LibraryError::LimitReached(n) => write!(f, "limit of {} books reached", n),
            }
        }
    }

    impl std::error::Error for LibraryError {}
}

mod models {
    #[derive(Debug, Clone)]
    pub struct Book {
        pub id: u32,
        pub title: String,
        pub author: String,
        pub borrowed_by: Option<String>,
    }

    impl Book {
        pub fn new(id: u32, title: impl Into<String>, author: impl Into<String>) -> Self {
            Self {
                id,
                title: title.into(),
                author: author.into(),
                borrowed_by: None,
            }
        }

        pub fn is_available(&self) -> bool {
            self.borrowed_by.is_none()
        }
    }
}

mod library {
    use super::errors::LibraryError;
    use super::models::Book;
    use std::collections::HashMap;

    const MAX_BOOKS: usize = 2;

    pub struct Library {
        books: Vec<Book>,
        counts: HashMap<String, usize>,
    }

    impl Library {
        pub fn new() -> Self {
            Library {
                books: Vec::new(),
                counts: HashMap::new(),
            }
        }

        pub fn add(&mut self, title: &str, author: &str) -> u32 {
            let id = self.books.len() as u32 + 1;
            self.books.push(Book::new(id, title, author));
            id
        }

        pub fn borrow_book(&mut self, id: u32, person: &str) -> Result<&Book, LibraryError> {
            let count = self.counts.entry(person.to_string()).or_insert(0);
            if *count >= MAX_BOOKS {
                return Err(LibraryError::LimitReached(MAX_BOOKS));
            }
            let book = self
                .books
                .iter_mut()
                .find(|b| b.id == id)
                .ok_or(LibraryError::BookNotFound(id))?;
            if let Some(by) = &book.borrowed_by {
                return Err(LibraryError::AlreadyBorrowed {
                    title: book.title.clone(),
                    by: by.clone(),
                });
            }
            book.borrowed_by = Some(person.to_string());
            *count += 1;
            Ok(book)
        }

        pub fn available(&self) -> impl Iterator<Item = &Book> + '_ {
            self.books.iter().filter(|b| b.is_available())
        }
    }
}

use errors::LibraryError;
use library::Library;

fn main() {
    let mut lib = Library::new();
    lib.add("Dune", "Herbert");
    lib.add("Emma", "Austen");
    lib.add("Ulysses", "Joyce");
    lib.add("Hamlet", "Shakespeare");
    let steps = [(1, "ann"), (1, "bob"), (2, "ann"), (3, "ann"), (9, "bob")];
    for (id, who) in steps {
        match lib.borrow_book(id, who) {
            Ok(book) => println!("{} took {} by {}", who, book.title, book.author),
            Err(LibraryError::LimitReached(n)) => println!("{} has {} already", who, n),
            Err(e) => println!("sorry {}: {}", who, e),
        }
    }
    let left: Vec<_> = lib.available().map(|b| b.title.as_str()).collect();
    println!("left: {}", left.join(", "));
}

//! A gate between the relay of a test and the database, which a test shuts. The
//! relay then runs and answers, and each statement it sends fails.

use tokio::io::copy_bidirectional;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;

/// The address of the database behind the gate, as `docker-compose.yml` serves it.
const DATABASE: &str = "127.0.0.1:5432";

/// The gate of one relay. It opens and shuts with no trace on the database, so
/// the other tests of the run see nothing of it.
pub struct Gate {
    shut: watch::Sender<bool>,
    port: u16,
}

impl Gate {
    /// Opens a gate on a free port.
    pub async fn open() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("a port for the gate");
        let port = listener.local_addr().expect("the gate's address").port();
        let (shut, seen) = watch::channel(false);
        tokio::spawn(async move {
            while let Ok((mut relay, _)) = listener.accept().await {
                let mut seen = seen.clone();
                // A refused connection would make the relay wait. One that
                // closes at once fails its statement at once.
                if *seen.borrow() {
                    continue;
                }
                tokio::spawn(async move {
                    let Ok(mut database) = TcpStream::connect(DATABASE).await else {
                        return;
                    };
                    tokio::select! {
                        _ = seen.wait_for(|shut| *shut) => {}
                        _ = copy_bidirectional(&mut relay, &mut database) => {}
                    }
                });
            }
        });
        Self { shut, port }
    }

    /// The database as the relay reaches it, through this gate.
    pub fn database_url(&self) -> String {
        format!("postgres://ambre:ambre@127.0.0.1:{}/ambre_dev", self.port)
    }

    /// Drops each connection to the database, and the ones that come.
    pub fn shut(&self) {
        self.shut.send_replace(true);
    }

    /// Lets the relay reach the database again.
    pub fn reopen(&self) {
        self.shut.send_replace(false);
    }
}

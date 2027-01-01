//! The one way every mode opens Central's database: with the deployment its
//! document names, which is compared with the one the database was migrated for
//! (`docs/operations.md` §"Running staging"). Two documents on one host that
//! disagree stop here, before anything is read or written.
use central_api::{Deployment, Error};
use central_postgres::{
    AccountStore, DatabaseConnection, DevConfig, ServerConfig, StoreError, belongs_to, connect_dev,
    connect_server,
};

/// What an operator reads when a document and its database disagree.
const DISAGREE: &str =
    "central: the database belongs to another deployment than the document says; nothing was done";

/// An operator login's pool on the deployed server.
pub(super) async fn open(
    database: ServerConfig,
    deployment: Deployment,
) -> Result<DatabaseConnection, StoreError> {
    told(connect_server(database, deployment).await)
}

/// The same on a loopback fixture.
pub(super) async fn open_fixture(
    database: DevConfig,
    deployment: Deployment,
) -> Result<DatabaseConnection, StoreError> {
    told(belongs_to(connect_dev(database).await?, deployment).await)
}

/// The runtime login's store on the deployed server.
pub(super) async fn open_accounts(
    database: ServerConfig,
    deployment: Deployment,
) -> Result<AccountStore, ()> {
    AccountStore::connect(database, deployment)
        .await
        .map_err(|error| {
            if error == Error::Conflict {
                eprintln!("{DISAGREE}");
            }
        })
}

fn told<T>(opened: Result<T, StoreError>) -> Result<T, StoreError> {
    if matches!(opened, Err(StoreError::WrongDeployment)) {
        eprintln!("{DISAGREE}");
    }
    opened
}

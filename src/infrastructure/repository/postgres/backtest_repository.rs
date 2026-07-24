use async_trait::async_trait;
use sqlx::PgPool;
use sqlx::types::Json;

use crate::application::ports::output::{
    BacktestRecord, BacktestRepository, JobStatus, OptimizationRecord, OptimizationRepository,
    RepositoryError,
};
use crate::domain::backtest::BacktestResult;
use crate::domain::optimizer::OptimizationResult;
use crate::domain::shared::{BacktestId, Id, OptimizationId, Timestamp};

fn status_to_str(status: JobStatus) -> &'static str {
    match status {
        JobStatus::Queued => "QUEUED",
        JobStatus::Running => "RUNNING",
        JobStatus::Completed => "COMPLETED",
        JobStatus::Failed => "FAILED",
        JobStatus::Cancelled => "CANCELLED",
    }
}

fn status_from_str(value: &str) -> JobStatus {
    match value {
        "RUNNING" => JobStatus::Running,
        "COMPLETED" => JobStatus::Completed,
        "FAILED" => JobStatus::Failed,
        "CANCELLED" => JobStatus::Cancelled,
        _ => JobStatus::Queued,
    }
}

fn map_sqlx_err(err: sqlx::Error) -> RepositoryError {
    RepositoryError::Unavailable(err.to_string())
}

/// Uses SQLx's runtime-checked API (`query`/`query_as` with manual row
/// extraction), not the compile-time `query!`/`query_as!` macros —
/// those require either a live `DATABASE_URL` or a committed `.sqlx`
/// prepare-cache at `cargo check` time, which would break "the crate
/// builds without any external service running" (see docs/decisions).
pub struct PostgresBacktestRepository {
    pool: PgPool,
}

impl PostgresBacktestRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl BacktestRepository for PostgresBacktestRepository {
    async fn save(&self, record: &BacktestRecord) -> Result<(), RepositoryError> {
        sqlx::query(
            "INSERT INTO backtests (backtest_id, status, result, error_message, candles_processed, total_candles, trades_so_far, created_at, completed_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
             ON CONFLICT (backtest_id) DO UPDATE SET
                status = EXCLUDED.status,
                result = EXCLUDED.result,
                error_message = EXCLUDED.error_message,
                candles_processed = EXCLUDED.candles_processed,
                total_candles = EXCLUDED.total_candles,
                trades_so_far = EXCLUDED.trades_so_far,
                completed_at = EXCLUDED.completed_at",
        )
        .bind(record.backtest_id.value())
        .bind(status_to_str(record.status))
        .bind(record.result.as_ref().map(Json))
        .bind(&record.error_message)
        .bind(record.candles_processed as i64)
        .bind(record.total_candles as i64)
        .bind(record.trades_so_far as i64)
        .bind(record.created_at.value())
        .bind(record.completed_at.map(|t| t.value()))
        .execute(&self.pool)
        .await
        .map_err(map_sqlx_err)?;
        Ok(())
    }

    async fn get(&self, id: BacktestId) -> Result<Option<BacktestRecord>, RepositoryError> {
        let row = sqlx::query_as::<_, BacktestRow>(
            "SELECT backtest_id, status, result, error_message, candles_processed, total_candles, trades_so_far, created_at, completed_at
             FROM backtests WHERE backtest_id = $1",
        )
        .bind(id.value())
        .fetch_optional(&self.pool)
        .await
        .map_err(map_sqlx_err)?;

        Ok(row.map(TryInto::try_into).transpose()?)
    }

    async fn update_progress(
        &self,
        id: BacktestId,
        candles_processed: u64,
        trades_so_far: u64,
    ) -> Result<(), RepositoryError> {
        sqlx::query("UPDATE backtests SET candles_processed = $2, trades_so_far = $3 WHERE backtest_id = $1")
            .bind(id.value())
            .bind(candles_processed as i64)
            .bind(trades_so_far as i64)
            .execute(&self.pool)
            .await
            .map_err(map_sqlx_err)?;
        Ok(())
    }
}

#[derive(sqlx::FromRow)]
struct BacktestRow {
    backtest_id: uuid::Uuid,
    status: String,
    result: Option<Json<BacktestResult>>,
    error_message: Option<String>,
    candles_processed: i64,
    total_candles: i64,
    trades_so_far: i64,
    created_at: chrono::DateTime<chrono::Utc>,
    completed_at: Option<chrono::DateTime<chrono::Utc>>,
}

impl TryFrom<BacktestRow> for BacktestRecord {
    type Error = RepositoryError;
    fn try_from(row: BacktestRow) -> Result<Self, Self::Error> {
        Ok(BacktestRecord {
            backtest_id: Id::new(row.backtest_id)
                .map_err(|e| RepositoryError::OperationFailed(e.to_string()))?,
            status: status_from_str(&row.status),
            result: row.result.map(|Json(r)| r),
            error_message: row.error_message,
            candles_processed: row.candles_processed as u64,
            total_candles: row.total_candles as u64,
            trades_so_far: row.trades_so_far as u64,
            created_at: Timestamp::new(row.created_at),
            completed_at: row.completed_at.map(Timestamp::new),
        })
    }
}

#[async_trait]
impl OptimizationRepository for PostgresBacktestRepository {
    async fn save(&self, record: &OptimizationRecord) -> Result<(), RepositoryError> {
        sqlx::query(
            "INSERT INTO optimizations (optimization_id, status, result, error_message, iterations_evaluated, total_iterations, created_at, completed_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
             ON CONFLICT (optimization_id) DO UPDATE SET
                status = EXCLUDED.status,
                result = EXCLUDED.result,
                error_message = EXCLUDED.error_message,
                iterations_evaluated = EXCLUDED.iterations_evaluated,
                total_iterations = EXCLUDED.total_iterations,
                completed_at = EXCLUDED.completed_at",
        )
        .bind(record.optimization_id.value())
        .bind(status_to_str(record.status))
        .bind(record.result.as_ref().map(Json))
        .bind(&record.error_message)
        .bind(record.iterations_evaluated as i32)
        .bind(record.total_iterations as i32)
        .bind(record.created_at.value())
        .bind(record.completed_at.map(|t| t.value()))
        .execute(&self.pool)
        .await
        .map_err(map_sqlx_err)?;
        Ok(())
    }

    async fn get(&self, id: OptimizationId) -> Result<Option<OptimizationRecord>, RepositoryError> {
        let row = sqlx::query_as::<_, OptimizationRow>(
            "SELECT optimization_id, status, result, error_message, iterations_evaluated, total_iterations, created_at, completed_at
             FROM optimizations WHERE optimization_id = $1",
        )
        .bind(id.value())
        .fetch_optional(&self.pool)
        .await
        .map_err(map_sqlx_err)?;

        Ok(row.map(TryInto::try_into).transpose()?)
    }
}

#[derive(sqlx::FromRow)]
struct OptimizationRow {
    optimization_id: uuid::Uuid,
    status: String,
    result: Option<Json<OptimizationResult>>,
    error_message: Option<String>,
    iterations_evaluated: i32,
    total_iterations: i32,
    created_at: chrono::DateTime<chrono::Utc>,
    completed_at: Option<chrono::DateTime<chrono::Utc>>,
}

impl TryFrom<OptimizationRow> for OptimizationRecord {
    type Error = RepositoryError;
    fn try_from(row: OptimizationRow) -> Result<Self, Self::Error> {
        Ok(OptimizationRecord {
            optimization_id: Id::new(row.optimization_id)
                .map_err(|e| RepositoryError::OperationFailed(e.to_string()))?,
            status: status_from_str(&row.status),
            result: row.result.map(|Json(r)| r),
            error_message: row.error_message,
            iterations_evaluated: row.iterations_evaluated as u32,
            total_iterations: row.total_iterations as u32,
            created_at: Timestamp::new(row.created_at),
            completed_at: row.completed_at.map(Timestamp::new),
        })
    }
}

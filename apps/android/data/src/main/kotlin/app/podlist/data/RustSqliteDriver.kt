package app.podlist.data

import uniffi.podlist_core_ffi.CoreFfiException
import uniffi.podlist_core_ffi.CoreSqlResult
import uniffi.podlist_core_ffi.CoreSqlValue
import uniffi.podlist_core_ffi.CoreSqliteDb

/** SQLite exception raised by the bundled Rust `rusqlite` engine (`CoreSqliteDb`). */
class PodListSqliteException(message: String, cause: Throwable? = null) : RuntimeException(message, cause)

/** Drop-in SQLite statement facade backed by Rust's cached `rusqlite` statements. */
class PodListSqliteStatement internal constructor(
    private val db: CoreSqliteDb,
    private val sql: String,
) : AutoCloseable {
    private val bindings = ArrayList<CoreSqlValue>()
    private var result: CoreSqlResult? = null
    private var rowIndex = -1

    private fun setBinding(index: Int, value: CoreSqlValue) {
        val zeroBased = index - 1
        while (bindings.size <= zeroBased) bindings.add(CoreSqlValue.Null)
        bindings[zeroBased] = value
    }

    fun bindNull(index: Int) = setBinding(index, CoreSqlValue.Null)
    fun bindLong(index: Int, value: Long) = setBinding(index, CoreSqlValue.Integer(value))
    fun bindDouble(index: Int, value: Double) = setBinding(index, CoreSqlValue.Real(value))
    fun bindText(index: Int, value: String) = setBinding(index, CoreSqlValue.Text(value))
    fun bindBlob(index: Int, value: ByteArray) = setBinding(index, CoreSqlValue.Blob(value))

    fun step(): Boolean {
        val current = result ?: try {
            db.query(sql, ArrayList(bindings)).also { result = it }
        } catch (error: CoreFfiException) {
            throw PodListSqliteException(error.message ?: "SQLite error", error)
        }
        rowIndex++
        return rowIndex < current.rows.size
    }

    private fun currentRow(): List<CoreSqlValue> {
        val current = result ?: throw PodListSqliteException("Statement has not been stepped")
        return current.rows[rowIndex]
    }

    fun getColumnCount(): Int = result?.columns?.size ?: 0

    fun getColumnName(index: Int): String =
        (result ?: throw PodListSqliteException("Statement has not been stepped")).columns[index]

    fun getColumnType(index: Int): Int = when (currentRow()[index]) {
        is CoreSqlValue.Integer -> 1
        is CoreSqlValue.Real -> 2
        is CoreSqlValue.Text -> 3
        is CoreSqlValue.Blob -> 4
        CoreSqlValue.Null -> 5
    }

    fun isNull(index: Int): Boolean = currentRow()[index] is CoreSqlValue.Null

    fun getLong(index: Int): Long = when (val v = currentRow()[index]) {
        is CoreSqlValue.Integer -> v.value
        is CoreSqlValue.Real -> v.value.toLong()
        is CoreSqlValue.Text -> v.value.toLongOrNull() ?: 0L
        CoreSqlValue.Null, is CoreSqlValue.Blob -> 0L
    }

    fun getDouble(index: Int): Double = when (val v = currentRow()[index]) {
        is CoreSqlValue.Real -> v.value
        is CoreSqlValue.Integer -> v.value.toDouble()
        is CoreSqlValue.Text -> v.value.toDoubleOrNull() ?: 0.0
        CoreSqlValue.Null, is CoreSqlValue.Blob -> 0.0
    }

    fun getText(index: Int): String = when (val v = currentRow()[index]) {
        is CoreSqlValue.Text -> v.value
        is CoreSqlValue.Integer -> v.value.toString()
        is CoreSqlValue.Real -> v.value.toString()
        is CoreSqlValue.Blob -> String(v.value, Charsets.UTF_8)
        CoreSqlValue.Null -> ""
    }

    fun getBlob(index: Int): ByteArray = when (val v = currentRow()[index]) {
        is CoreSqlValue.Blob -> v.value
        is CoreSqlValue.Text -> v.value.toByteArray(Charsets.UTF_8)
        else -> ByteArray(0)
    }

    fun reset() {
        result = null
        rowIndex = -1
    }

    fun clearBindings() {
        bindings.clear()
    }

    override fun close() {
        reset()
        clearBindings()
    }
}

/** Drop-in SQLite connection facade backed by Rust's bundled `CoreSqliteDb`. */
class PodListSqliteConnection internal constructor(internal val db: CoreSqliteDb) : AutoCloseable {
    fun prepare(sql: String): PodListSqliteStatement = PodListSqliteStatement(db, sql)

    override fun close() {
        db.close()
    }
}

object RustSqliteDriver {
    fun open(path: String): PodListSqliteConnection = try {
        val db = if (path == ":memory:") CoreSqliteDb.openInMemory() else CoreSqliteDb.open(path, readOnly = false)
        PodListSqliteConnection(db)
    } catch (error: CoreFfiException) {
        throw PodListSqliteException(error.message ?: "Failed to open SQLite database", error)
    }
}

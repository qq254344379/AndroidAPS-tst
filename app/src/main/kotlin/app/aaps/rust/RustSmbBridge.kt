package app.aaps.rust

import android.content.Context
import android.util.Log
import app.aaps.plugins.aps.openAPSSMB.RustSmbShadow

/**
 * JNI binding for `libaaps_smb_core.so`, the Rust side of the SMB loop.
 *
 * Design rules, on purpose:
 *
 * * **Optional.** A build without the native library (any CI job that does not run `cargo ndk`, the
 *   JVM desktop build, iOS, unit tests) simply logs one line and leaves the loop byte-for-byte as
 *   it was. [System.loadLibrary] failing is a normal outcome here, not an error path.
 * * **Shadow by default.** Attaching does not change any decision. Rust answers are compared with
 *   the Kotlin ones and differences go to the APS console log; the per helper switches in
 *   [RustSmbShadow] make Rust authoritative, and they stay off until that log is clean on real data.
 * * **Nothing here is a safety layer of its own.** The Kotlin code keeps doing the actual work, so a
 *   panic, an ABI skew or a missing `.so` cannot leave the loop without an answer.
 */
object RustSmbBridge : RustSmbShadow.Delegate {

    private const val TAG = "RustSmbBridge"
    private const val PREFS = "rust_smb"
    private const val KEY_ENFORCE = "enforce"

    /** Must match `ABI_VERSION` in `rust/aaps-smb-core/src/lib.rs`. */
    private const val EXPECTED_ABI = 1

    @Volatile
    private var attached = false

    @Volatile
    private var status: String = "not attached"

    /** Human readable state, for diagnostics screens / bug reports. */
    val state: String get() = status

    fun install(context: Context) {
        if (attached) return
        if (!loadLibrary()) return
        val abi = try {
            nativeAbiVersion()
        } catch (t: Throwable) {
            Log.w(TAG, "native ABI probe failed: ${t.javaClass.simpleName}")
            return
        }
        if (abi != EXPECTED_ABI) {
            Log.w(TAG, "libaaps_smb_core ABI $abi != $EXPECTED_ABI, staying on Kotlin only")
            status = "abi mismatch ($abi)"
            return
        }
        // The old single `enforce` flag is deliberately not read any more: takeover is per helper now and
        // lives in AAPS preferences, refreshed by OpenAPSSMBPlugin on every loop. Reading it here would
        // silently override those switches on startup.
        val legacy = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getBoolean(KEY_ENFORCE, false)
        if (legacy) Log.i(TAG, "legacy rust_smb/$KEY_ENFORCE=true ignored, per helper switches are authoritative")
        RustSmbShadow.delegate = this
        attached = true
        status = "attached abi=$abi (takeover per helper, see Rust SMB core settings)"
        Log.i(TAG, status)
    }

    private fun loadLibrary(): Boolean =
        try {
            System.loadLibrary("aaps_smb_core")
            true
        } catch (t: Throwable) {
            status = "library missing"
            Log.i(TAG, "libaaps_smb_core not in this build, SMB stays pure Kotlin (${t.javaClass.simpleName})")
            false
        }

    // ---- RustSmbShadow.Delegate -------------------------------------------------------------

    override fun clampRate(
        requestedRate: Double,
        maxBasal: Double,
        maxDailyBasal: Double,
        maxDailySafetyMultiplier: Double,
        currentBasalSafetyMultiplier: Double,
        currentBasal: Double
    ): Double = nativeClampRate(
        requestedRate, maxBasal, maxDailyBasal, maxDailySafetyMultiplier, currentBasalSafetyMultiplier, currentBasal
    )

    override fun tempCode(
        requestedRate: Double,
        duration: Int,
        maxBasal: Double,
        maxDailyBasal: Double,
        maxDailySafetyMultiplier: Double,
        currentBasalSafetyMultiplier: Double,
        currentBasal: Double,
        skipNeutralTemps: Boolean,
        currentTempRate: Double,
        currentTempDuration: Int
    ): Int = nativeTempCode(
        requestedRate, duration, maxBasal, maxDailyBasal, maxDailySafetyMultiplier, currentBasalSafetyMultiplier, currentBasal,
        skipNeutralTemps, currentTempRate, currentTempDuration
    )

    override fun enableSmb(
        microBolusAllowed: Boolean,
        allowSmbWithHighTemptarget: Boolean,
        temptargetSet: Boolean,
        targetBg: Double,
        enableSmbAlways: Boolean,
        enableSmbWithCob: Boolean,
        mealCob: Double,
        enableSmbAfterCarbs: Boolean,
        carbs: Double,
        enableSmbWithTemptarget: Boolean
    ): Boolean = nativeEnableSmb(
        microBolusAllowed, allowSmbWithHighTemptarget, temptargetSet, targetBg, enableSmbAlways,
        enableSmbWithCob, mealCob, enableSmbAfterCarbs, carbs, enableSmbWithTemptarget
    )

    override fun zeroTempMinutes(worstCaseInsulinReq: Double, currentBasal: Double): Int =
        nativeZeroTempMinutes(worstCaseInsulinReq, currentBasal)

    override fun expectedDelta(targetBg: Double, eventualBg: Double, bgi: Double): Double =
        nativeExpectedDelta(targetBg, eventualBg, bgi)

    // ---- native ----------------------------------------------------------------------------
    // Scalar in, scalar out: see rust/aaps-smb-core/src/jni.rs

    private external fun nativeAbiVersion(): Int

    private external fun nativeClampRate(
        requestedRate: Double,
        maxBasal: Double,
        maxDailyBasal: Double,
        maxDailySafetyMultiplier: Double,
        currentBasalSafetyMultiplier: Double,
        currentBasal: Double
    ): Double

    private external fun nativeTempCode(
        requestedRate: Double,
        duration: Int,
        maxBasal: Double,
        maxDailyBasal: Double,
        maxDailySafetyMultiplier: Double,
        currentBasalSafetyMultiplier: Double,
        currentBasal: Double,
        skipNeutralTemps: Boolean,
        currentTempRate: Double,
        currentTempDuration: Int
    ): Int

    private external fun nativeEnableSmb(
        microBolusAllowed: Boolean,
        allowSmbWithHighTemptarget: Boolean,
        temptargetSet: Boolean,
        targetBg: Double,
        enableSmbAlways: Boolean,
        enableSmbWithCob: Boolean,
        mealCob: Double,
        enableSmbAfterCarbs: Boolean,
        carbs: Double,
        enableSmbWithTemptarget: Boolean
    ): Boolean

    private external fun nativeZeroTempMinutes(worstCaseInsulinReq: Double, currentBasal: Double): Int

    private external fun nativeExpectedDelta(targetBg: Double, eventualBg: Double, bgi: Double): Double
}

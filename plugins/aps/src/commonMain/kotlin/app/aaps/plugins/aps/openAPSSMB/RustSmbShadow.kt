package app.aaps.plugins.aps.openAPSSMB

/**
 * Optional bridge to the Rust SMB core (`libaaps_smb_core.so`).
 *
 * The Android app attaches a [Delegate] from `RustSmbBridge` during startup, and only when the
 * native library actually shipped in that build. In every other situation — JVM desktop build, iOS,
 * `androidHostTest`, a build produced without the Rust step — [delegate] stays `null` and the
 * Kotlin code below runs exactly as before.
 *
 * Default mode is shadow: the Kotlin answer is always the one used, the Rust answer is only compared
 * against it and a difference is written to the APS console log. [enforce] is the switch that lets
 * Rust replace the Kotlin answer; it stays off until the shadow log is clean on real data.
 */
object RustSmbShadow {

    /**
     * Implemented on Android by a thin JNI wrapper. Every method mirrors one pure helper of
     * [DetermineBasalSMB]; none of them touches state, clock or I/O.
     */
    interface Delegate {

        /** Clamped rate that may be requested, i.e. `round_basal()` of the clamped input. */
        fun clampRate(
            requestedRate: Double,
            maxBasal: Double,
            maxDailyBasal: Double,
            maxDailySafetyMultiplier: Double,
            currentBasalSafetyMultiplier: Double,
            currentBasal: Double
        ): Double

        /**
         * Which `setTempBasal()` branch applies:
         * 0 NoTempRequired, 1 CancelTemp, 2 DoNothing, 3 NeutralTemp, 4 Temp.
         */
        fun tempCode(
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

        /** `enable_smb()` as a plain flag. */
        fun enableSmb(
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

        fun zeroTempMinutes(worstCaseInsulinReq: Double, currentBasal: Double): Int

        fun expectedDelta(targetBg: Double, eventualBg: Double, bgi: Double): Double
    }

    @Volatile
    var delegate: Delegate? = null

    /** `false` (default) = observe only. `true` = the Rust answer wins. */
    @Volatile
    var enforce: Boolean = false

    val active: Boolean get() = delegate != null
}

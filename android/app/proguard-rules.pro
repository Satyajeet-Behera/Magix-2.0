# Magix Android R8 Full Mode / ProGuard rules

# Preserve attributes needed for Kotlin reflection, coroutines, and stack traces
-keepattributes SourceFile,LineNumberTable,Signature,InnerClasses,EnclosingMethod,RuntimeVisibleAnnotations,RuntimeVisibleParameterAnnotations
-renamesourcefileattribute SourceFile

# Entry points & Android components
-keep class com.magix.assistant.MainActivity { *; }
-keep class com.magix.assistant.services.MagixAccessibilityService { *; }
-keep class com.magix.assistant.services.MagixAccessibilityService$** { *; }
-keep class com.magix.assistant.services.VisibleElement { *; }
-keep class com.magix.assistant.services.ActionResult { *; }
-keep class com.magix.assistant.services.ActionResult$** { *; }
-keep class com.magix.assistant.services.ScreenCaptureService { *; }
-keep class com.magix.assistant.services.ScreenCaptureService$** { *; }

# Phase 3 security safeguards (must survive R8 full mode untouched)
-keep class com.magix.assistant.security.AllowedEndpoints { *; }
-keep class com.magix.assistant.security.AllowedEndpoints$** { *; }
-keep class com.magix.assistant.security.KeystoreSecretStore { *; }
-keep class com.magix.assistant.security.KeystoreSecretStore$** { *; }
-keep class com.magix.assistant.security.PrivacyExclusionList { *; }
-keep class com.magix.assistant.security.PrivacyExclusionList$** { *; }
-keep class com.magix.assistant.security.SafetyGate { *; }
-keep class com.magix.assistant.security.SafetyGate$** { *; }
-keep class com.magix.assistant.security.KillSwitchController { *; }
-keep class com.magix.assistant.security.KillSwitchController$** { *; }

# Protocol & Network models/clients
-keep class com.magix.assistant.protocol.MediaFrame { *; }
-keep class com.magix.assistant.protocol.MediaFrame$** { *; }
-keep class com.magix.assistant.network.ProviderClient { *; }
-keep class com.magix.assistant.network.ProviderClient$** { *; }
-keep class com.magix.assistant.network.Provider { *; }

# Kotlin Coroutines ServiceLoader & volatile fields
-keepnames class kotlinx.coroutines.internal.MainDispatcherFactory {}
-keepnames class kotlinx.coroutines.CoroutineExceptionHandler {}
-keepclassmembers class kotlinx.coroutines.** {
    volatile <fields>;
}
-dontwarn kotlinx.coroutines.**

# OkHttp / Okio reflection & optional platform classes
-keep class okhttp3.** { *; }
-keep interface okhttp3.** { *; }
-dontwarn okhttp3.**
-dontwarn okio.**
-dontwarn javax.annotation.**
-dontwarn org.conscrypt.**
-dontwarn org.bouncycastle.**
-dontwarn org.openjsse.**

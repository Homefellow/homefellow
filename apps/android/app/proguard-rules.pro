# Homefellow Android release ProGuard / R8 rules

# Keep JNA runtime, structures, callbacks, and native bridges (required by UniFFI).
-keep class com.sun.jna.** { *; }
-keep class * implements com.sun.jna.** { *; }
-keep class * extends com.sun.jna.Structure { *; }
-keepclassmembers class * extends com.sun.jna.Structure {
    public <fields>;
    public <init>(...);
}
-keepclassmembers class * implements com.sun.jna.Callback {
    public <methods>;
}
-dontwarn com.sun.jna.**
-dontwarn java.awt.**
-dontwarn javax.naming.**

# Keep UniFFI generated bindings and native handles.
-keep class uniffi.** { *; }
-keep interface uniffi.** { *; }
-keepclassmembers class uniffi.** { *; }

# Keep Homefellow core bridge classes and callbacks handed to Rust over UniFFI.
-keep class org.homefellow.app.core.** { *; }

# Keep Kotlin metadata and coroutine machinery used by reflection/JNA.
-keepattributes RuntimeVisibleAnnotations, RuntimeInvisibleAnnotations, Signature, InnerClasses, EnclosingMethod
-keep class kotlin.Metadata { *; }
-keepclassmembers class kotlinx.coroutines.** { volatile <fields>; }

# Keep Biometric and CameraX classes invoked reflectively.
-keep class androidx.biometric.** { *; }
-keep class androidx.camera.** { *; }
-keep class androidx.work.** { *; }

# OkHttp references optional JVM TLS providers (Conscrypt/BouncyCastle/OpenJSSE) not bundled on Android.
-dontwarn okhttp3.**
-dontwarn okio.**
-dontwarn org.codehaus.mojo.animal_sniffer.**
-dontwarn org.conscrypt.**
-dontwarn org.bouncycastle.**
-dontwarn org.openjsse.**

# Keep the effective, public build settings inspectable in the packaged DEX.
-keep class org.homefellow.app.BuildConfig { *; }

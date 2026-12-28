# What each graphics option sets

Read from build 26007962 (`DefaultDeviceProfiles.ini` patch level 23, `WindowsDeviceProfiles.ini` patch level 23) on 2026-12-28.
Regenerate after a game patch: `bl4-inspect options`. The option names are the keys, the level names the values of `GraphicsSettings`
in `GameUserSettings.ini`. Empty cell = this level does not set the variable.

## Lumen - Lighting Quality

| Variable | Low | Medium | High | VeryHigh |
|---|---|---|---|---|
| `r.Lumen.DiffuseIndirect.Allow` | 1 | 1 | 1 | 1 |
| `r.Lumen.TranslucencyVolume.GridPixelSize` | 64 | 64 | 32 | 32 |
| `r.LumenScene.Radiosity` | 0 | 0 | 1 | 1 |
| `r.Lumen.TraceMeshSDFs.Allow` | 0 | 0 | 0 | 1 |
| `r.Lumen.ScreenProbeGather.RadianceCache.ProbeResolution` | 16 | 16 | 32 | 32 |
| `r.Lumen.ScreenProbeGather.DownsampleFactor` | 32 | 32 | 32 | 24 |
| `r.Lumen.ScreenProbeGather.TracingOctahedronResolution` | 8 | 8 | 16 | 16 |
| `r.Lumen.ScreenProbeGather.StochasticInterpolation` | 1 | 0 | 0 | 0 |
| `r.Lumen.ScreenProbeGather.FullResolutionJitterWidth` | 1 | 1 | 1 | .5 |
| `r.Lumen.TranslucencyVolume.TraceFromVolume` | 0 | 0 | 1 | 1 |
| `r.Lumen.TranslucencyVolume.TracingOctahedronResolution` | 3 | 3 | 3 | 4 |
| `r.Lumen.TranslucencyVolume.RadianceCache.ProbeResolution` | 8 | 8 | 8 | 16 |
| `r.LumenScene.SurfaceCache.CardCaptureRefreshFraction` | 0 | 0.125 | 0.125 | 0.125 |
| `r.Lumen.ScreenProbeGather.TwoSidedFoliageBackfaceDiffuse` | 0 | 0 | 0 | 1 |
| `r.Lumen.ScreenProbeGather.ShortRangeAO` | 0 | 1 | 1 | 1 |
| `r.LightMaxDrawDistanceScale` | .5 | 1 | 1 | 1 |

## Shadows - Shadow Quality

| Variable | StaticOnly | Low | Medium | High | VeryHigh |
|---|---|---|---|---|---|
| `r.LightFunctionQuality` | 0 | 0 | 1 | 1 | 1 |
| `r.ShadowQuality` | 1 | 1 | 3 | 3 | 5 |
| `r.Shadow.CSM.MaxCascades` | 2 | 2 | 2 | 2 | 10 |
| `r.Shadow.MaxResolution` | 512 | 512 | 1024 | 1024 | 2048 |
| `r.Shadow.MaxCSMResolution` | 512 | 512 | 1024 | 1024 | 2048 |
| `r.Shadow.RadiusThreshold` | 0.06 | 0.06 | 0.05 | 0.05 | 0.01 |
| `r.Shadow.DistanceScale` | 0.6 | 0.6 | 0.7 | 0.85 | 1.0 |
| `r.Shadow.CSM.TransitionScale` | 0 | 0 | 0.25 | 0.8 | 1.0 |
| `r.Shadow.PreShadowResolutionFactor` | 0.5 | 0.5 | 0.5 | 0.5 | 1.0 |
| `r.DistanceFieldShadowing` | 0 | 0 | 0 | 1 | 1 |
| `r.DistanceFieldAO` | 0 | 0 |  | 1 | 1 |
| `r.MinScreenRadiusForLights` | 0.06 | 0.06 | 0.06 | 0.045 | 0.03 |
| `r.CapsuleShadows` | 0 | 0 | 1 | 1 | 1 |
| `r.Shadow.Virtual.MaxPhysicalPages` | 1024 | 1024 | 2048 | 2048 | 4096 |
| `r.Shadow.Virtual.ResolutionLodBiasLocal` | 0.5 | 0.5 | 0.0 | 0.0 | 0.0 |
| `r.Shadow.Virtual.SMRT.RayCountLocal` | 0 | 0 | 4 | 8 | 8 |
| `r.Shadow.Virtual.SMRT.SamplesPerRayLocal` | 2 | 2 | 2 | 4 | 4 |
| `r.Shadow.GbxDisableShadowOnLowEnd` | 1 | 0 | 0 | 0 | 0 |
| `r.Shadow.GbxDisableSkeletalMeshShadowOnLowEnd` | 1 | 0 | 0 | 0 | 0 |
| `r.gbx.Shadow.SplitProjection` | 0 | 2 | 2 | 2 | 2 |
| `gbx.StandInViewer.Shadow.Virtual.MaxPhysicalPages` | 256 | 256 | 512 | 512 | 1024 |
| `r.AOQuality` |  |  |  | 1 | 2 |
| `r.gbx.Shadow.SplitProjection.CsmResolutionThirdPerson` |  |  |  |  | 2048 |
| `r.gbx.Shadow.SplitProjection.CsmResolutionFirstPerson` |  |  |  |  | 2048 |

## DirectionalShadows - Directional Shadow Quality

| Variable | Low | Medium | High | VeryHigh |
|---|---|---|---|---|
| `r.Shadow.Virtual.ResolutionLodBiasDirectional` | 0.5 | 0.0 | -0.5 | -1.5 |
| `r.Shadow.Virtual.ResolutionLodBiasDirectionalMoving` | 0.5 | 0.0 | -0.5 | -1.5 |
| `r.Shadow.Virtual.SMRT.RayCountDirectional` | 2 | 4 | 8 | 8 |
| `r.Shadow.Virtual.SMRT.SamplesPerRayDirectional` | 2 | 2 | 4 | 4 |

## Reflections - Reflections Quality

| Variable | Low | Medium | High | VeryHigh |
|---|---|---|---|---|
| `r.SSR.Quality` | 3 | 3 | 3 | 4 |
| `r.SSR.HalfResSceneColor` | 1 | 1 | 0 | 0 |
| `r.Lumen.Reflections.Allow` | 0 | 1 | 1 | 1 |
| `r.Lumen.Reflections.DownsampleFactor` |  | 2 | 1 | 1 |
| `r.Lumen.Reflections.MaxRoughnessToTraceClamp` |  | 0.2 | 0.2 | 0.4 |
| `r.Lumen.Reflections.MaxRoughnessToTraceForFoliage` |  | 0.0 | 0.0 | 0.0 |
| `r.gbx.Lumen.Reflections.LumenReflectionsOnlyForWaterPass` |  | 1 | 1 | 0 |

## NaniteQuality - Geometry Quality

| Variable | Low | Medium | High |
|---|---|---|---|
| `r.gbx.Nanite.GlobalWPODisableDistance` | 5000 | 10000 | 20000 |
| `r.gbx.Nanite.GlobalWPODisableDistanceScale` | 0.25 | 0.5 | 1 |
| `r.gbx.Nanite.GlobalShadowWPODisableDistance` | 1 | 1000 | 5000 |
| `r.gbx.Nanite.GlobalShadowWPODisableDistanceScale` | 0.25 | 0.5 | 1 |

## MaterialsQuality - Shading Quality

| Variable | Low | Medium | High |
|---|---|---|---|
| `sg.EffectsQuality` | 0 | 1 | 2 |
| `Gbx.Wind.Simulate` | 0 | 1 | 1 |

## VolumetricCloud - Volumetric Cloud

| Variable | Off | Low | Medium | High | VeryHigh |
|---|---|---|---|---|---|
| `r.VolumetricCloud` | 1 | 1 | 1 | 1 | 1 |
| `r.gbx.VolumetricCloudOffWhenAllowed` | 1 | 0 | 0 | 0 | 0 |
| `r.gbx.VolumetricCloud.SecondLightDisabled` | 1 | 1 | 1 | 1 | 1 |
| `r.VolumetricCloud.DistanceToSampleMaxCount` | 30 | 30 | 25 | 20 | 15 |
| `r.VolumetricCloud.StepSizeOnZeroConservativeDensity` | 3 | 3 | 2 | 2 | 2 |

## VolumetricCloudShadows - Volumetric Cloud Shadows

| Variable | Disabled | Enabled |
|---|---|---|
| `r.VolumetricCloud.ShadowMap` | 0 | 1 |

## PostProcessQuality - Post-Process Quality

| Variable | Low | Medium | High | VeryHigh |
|---|---|---|---|---|
| `r.AmbientOcclusionMipLevelFactor` | 1.0 | 0.6 | 0.4 | 0.4 |
| `r.AmbientOcclusionMaxQuality` | 60 | 100 | 100 | 100 |
| `r.AmbientOcclusionLevels` | -1 | -1 | -1 | -1 |
| `r.AmbientOcclusionRadiusScale` | 1.5 | 1.5 | 1.0 | 1.0 |
| `r.DepthOfFieldQuality` | 1 | 2 | 2 | 4 |
| `r.RenderTargetPoolMin` | 350 | 400 | 400 | 1000 |
| `r.LensFlareQuality` | 0 | 2 | 2 | 3 |
| `r.SceneColorFringeQuality` | 0 | 1 | 1 | 1 |
| `r.EyeAdaptationQuality` | 2 | 2 | 2 | 2 |
| `r.BloomQuality` | 4 | 5 | 5 | 5 |
| `r.Bloom.ScreenPercentage` | 35.355 | 50.000 | 50.000 | 100 |
| `r.FastBlurThreshold` | 2 | 3 | 100 | 100 |
| `r.Upscale.Quality` | 2 | 2 | 3 | 3 |
| `r.LightShaftQuality` | 0 | 1 | 1 | 1 |
| `r.Filter.SizeScale` | 0.7 | 0.8 | 1 | 1 |
| `r.Tonemapper.Quality` | 2 | 5 | 5 | 5 |
| `r.DOF.Gather.ResolutionDivisor` | 2 | 2 | 2 | 1 |
| `r.DOF.Gather.AccumulatorQuality` | 1 | 1 | 1 | 1 |
| `r.DOF.Gather.PostfilterMethod` | 0 | 0 | 1 | 1 |
| `r.DOF.Gather.EnableBokehSettings` | 0 | 0 | 0 | 1 |
| `r.DOF.Gather.RingCount` | 3 | 3 | 4 | 5 |
| `r.DOF.Scatter.ForegroundCompositing` | 0 | 0 | 1 | 1 |
| `r.DOF.Scatter.BackgroundCompositing` | 0 | 0 | 2 | 2 |
| `r.DOF.Recombine.Quality` | 0 | 0 | 1 | 2 |
| `r.DOF.TemporalAAQuality` | 0 | 0 | 1 | 1 |
| `r.DOF.Kernel.MaxForegroundRadius` | 0.0036 | 0.0036 | 0.025 | 0.025 |
| `r.DOF.Kernel.MaxBackgroundRadius` | 0.006 | 0.012 | 0.025 | 0.025 |
| `r.DOF.Scatter.EnableBokehSettings` |  |  | 1 | 1 |
| `r.DOF.Scatter.MaxSpriteRatio` |  |  | 0.1 | 0.25 |
| `r.DOF.Recombine.EnableBokehSettings` |  |  | 0 | 1 |
| `r.GTAO.Numangles` |  |  |  | 4 |

## MotionBlurQuality - Motion Blur

| Variable | Off | Low | Medium | High | VeryHigh |
|---|---|---|---|---|---|
| `r.MotionBlurQuality` | 0 | 1 | 2 | 3 | 4 |
| `r.MotionBlur.HalfResGather` |  | 1 | 0 | 0 | 0 |
| `r.MotionBlur.Directions` |  | 1 | 1 | 2 | 2 |

## Foliage - Foliage Density

| Variable | Off | VeryLow | Low | Medium | High | VeryHigh |
|---|---|---|---|---|---|---|
| `foliage.DensityScale` | 0 | 0.02 | 0.2 | 0.4 | 0.7 | 1 |
| `grass.DensityScale` | 0 | 0.02 | 0.2 | 0.4 | 0.7 | 1 |
| `grass.CullDistanceScale` | 0 | 0.3 | 0.3 | 0.7 | 1 | 1 |

## Fog - Volumetric Fog

| Variable | Off | Low | Medium | High | VeryHigh |
|---|---|---|---|---|---|
| `r.VolumetricFog` | 1 | 1 | 1 | 1 | 1 |
| `r.gbx.VolumetricFogOffWhenAllowed` | 1 | 0 | 0 | 0 | 0 |
| `r.VolumetricFog.UpsampleJitterMultiplier` | 0.3 | 0.3 | 0.3 | 0.3 | 0.3 |
| `r.VolumetricFog.GridPixelSize` | 64 | 64 | 32 | 16 | 16 |
| `r.VolumetricFog.GridSizeZ` | 64 | 64 | 64 | 64 | 128 |
| `r.VolumetricFog.HistoryMissSupersampleCount` | 4 | 4 | 4 | 4 | 16 |

## Textures - Texture Quality

| Variable | Low | Medium | High | VeryHigh |
|---|---|---|---|---|
| `r.Streaming.MipBias` | 0 | 0 | 0 | 0 |
| `r.Streaming.AmortizeCPUToGPUCopy` | 1 | 0 | 0 | 0 |
| `r.Streaming.MaxNumTexturesToStreamPerFrame` | 8 | 0 | 0 | 0 |
| `r.Streaming.Boost` | 1 | 1 | 1 | 1.5 |
| `r.Streaming.LimitPoolSizeToVRAM` | 1 | 0 | 0 | 0 |
| `r.Streaming.PoolSize` | 1000 | 1600 | 2400 | 3000 |
| `r.VT.PoolSizeScale` | 1 | 1.5 | 2.5 | 4 |
| `r.Streaming.PoolSizeForMeshes` | 300 | 400 | 500 | 600 |

## TexturesStreamingSpeed - Textures Streaming Speed

| Variable | Medium | High | VeryHigh |
|---|---|---|---|
| `r.VT.MaxUploadsPerFrame` | 8 | 16 | 32 |
| `r.VT.MaxTilesProducedPerFrame` | 30 | 45 | 60 |
| `r.VT.MaxUploadsPerFrame.Streaming` |  |  | 16 |

## AnisotropicFiltering - Anisotropic Filtering

| Variable | Off | x1 | x2 | x4 | x8 | x16 |
|---|---|---|---|---|---|---|
| `r.MaxAnisotropy` | 0 | 1 | 2 | 4 | 8 | 16 |
| `r.VT.MaxAnisotropy` | 0 | 1 | 2 | 4 | 8 | 16 |

## Upscaling - Upscaling Quality

| Variable | UltraPerformance | Performance | Balanced | Quality | FullResolution |
|---|---|---|---|---|---|
| `r.ScreenPercentage` | 33.4 | 50 | 58.8 | 66 | 100 |
| `r.FidelityFX.FSR3.QualityMode` | 4 | 3 | 2 | 1 | 0 |
| `gbx.DLSS.QualityMode` | 5 | 4 | 3 | 2 | 0 |
| `r.XeSS.Quality` | 0 | 1 | 2 | 3 | 6 |

## SecondaryUpscaling - Spatial Upscaling Quality

| Variable | Performance | Balanced | Quality | UltraQuality | Disabled |
|---|---|---|---|---|---|
| `r.SecondaryScreenPercentage.GameViewport` | 75 | 80 | 85 | 90 | 100 |
| `r.FidelityFX.FSR.Enabled` | 1 | 1 | 1 | 1 | 0 |

## SceneCaptureUpscaling - Scene Capture Quality

| Variable | Low | High | FullResolution |
|---|---|---|---|
| `r.gbx.SceneCapture.UpscalingResolutionRatio` | 0.0 | 0.5 | 1.0 |

## TranslucencyResolution - (not in the menu)

| Variable | Performance | Balanced | Quality | UltraQuality | FullResolution |
|---|---|---|---|---|---|
| `r.SeparateTranslucencyScreenPercentage` | 50 | 58.8 | 66 | 77 | 100 |

## DepthOfField - Depth of field

| Variable | Disabled | Enabled |
|---|---|---|
| `r.gbx.DepthOfFieldCineOnly` | true | false |
| `r.gbx.ForceDepthOfFieldDisable` | true | false |

## AntiAliasingMethod - Anti-Aliasing

| Variable | Disabled | Enabled |
|---|---|---|
| `r.AntiAliasingMethod` | 0 | 1 |

## UpscalingMethod - Upscaling Method

| Variable | Disabled | DLSS | FSR | TSR | XeSS |
|---|---|---|---|---|---|
| `r.FidelityFX.FSR3.Enabled` | 0 | 0 | 1 | 0 | 0 |
| `r.NGX.DLSS.Enable` | 0 | 1 | 0 | 0 | 0 |
| `r.XeSS.Enabled` | 0 | 0 | 0 | 0 | 1 |
| `r.AntiAliasingMethod` |  | 4 | 2 | 4 | 4 |

## FrameGeneration - Frame Generation

| Variable | DLSSx3 | DLSSx2 | DLSSx1 | FSRx1 | XeSSx1 | Disabled |
|---|---|---|---|---|---|---|
| `r.Streamline.DLSSG.Enable` | 1 | 1 | 1 | 0 | 0 | 0 |
| `r.Streamline.DLSSG.FramesToGenerate` | 3 | 2 | 1 |  |  |  |
| `r.FidelityFX.FI.Enabled` | 0 | 0 | 0 | 1 | 0 | 0 |
| `r.XeFG.Enabled` | 0 | 0 | 0 | 0 | 1 | 0 |

## HLODLoadingRange - HLOD Loading Range

| Variable | Near | Medium | Far |
|---|---|---|---|
| `gbx.LoadingRange.World_P.City` | 0.7 | 0.8 | 1 |
| `gbx.LoadingRange.World_P.World_P_CityPOA_HL0_Merged` | 0.55 | 0.8 | 1 |
| `gbx.LoadingRange.World_P.World_P_City_HL0_Instanced` | 0.55 | 0.8 | 1 |
| `gbx.LoadingRange.World_P.World_P_City_HL1_Merged` | 0.5 | 0.8 | 1 |
| `gbx.LoadingRange.World_P.Landscape` | 0.5 | 0.5 | 1 |
| `gbx.LoadingRange.World_P.World_P_HL1_Merged` | 0.75 | 0.95 | 1.2 |
| `gbx.LoadingRange.World_P.MainGridUnsupportedHLOD` | 0.75 | 1.25 | 1.5 |
| `gbx.LoadingRange.World_P.World_P_HLODLayer_Instanced` | 0.75 | 1.25 | 1.5 |
| `gbx.LoadingRange.World_P.World_P_Biome_HL0_Large_Instanced` | 1 | 1.5 | 1.5 |
| `gbx.LoadingRange.World_P.World_P_Biome_HL0_Medium_Instanced` | 0.75 | 0.95 | 1.2 |
| `gbx.LoadingRange.World_P.World_P_Biome_HL1_Far_Instanced` | 1 | 1.5 | 1.5 |
| `gbx.LoadingRange.World_P.World_P_Biome_HL0_Near_Instanced` | 0.75 | 0.95 | 1.2 |
| `gbx.LoadingRange.World_P.World_P_HLODLayer_CliffInstanced` | 0.75 | 0.95 | 1.2 |

## GlobalSignedDistanceField - (handheld only)

| Variable | FastUpdate |
|---|---|
| `r.AOGlobalDistanceFieldPartialUpdates` | 1 |
| `r.AOGlobalDistanceFieldStaggeredUpdates` | 1 |
| `r.AOGlobalDistanceFieldCacheMostlyStaticSeparately` | 1 |
| `r.AOGlobalDistanceFieldClipmapUpdatesPerFrame` | 1 |
| `r.AOGlobalDistanceField.MinMeshSDFRadius` | 100 |
| `r.AOGlobalDistanceField.MinMeshSDFRadiusInVoxels` | 1 |

## RayTracing - (unused, ray tracing is not built in)

| Variable | Disabled | Enabled |
|---|---|---|
| `r.RayTracing.EnableInGame` | 0 | 1 |
| `r.SkinCache.DefaultBehavior` | 0 | 1 |

## Presets

| Option | low | medium | high | veryhigh | badass | handheld |
|---|---|---|---|---|---|---|
| lumen | low | medium | Medium | High | VeryHigh | low |
| Shadows | StaticOnly | Low | Medium | High | veryhigh | StaticOnly |
| DirectionalShadows | Low | Medium | High | High | VeryHigh | Low |
| VolumetricCloud | Off | Low | Medium | High | VeryHigh | Off |
| VolumetricCloudShadows | disabled | disabled | enabled | enabled | enabled | disabled |
| reflections | low | medium | High | High | VeryHigh | low |
| Foliage | Low | medium | High | High | VeryHigh | VeryLow |
| Fog | Off | High | High | VeryHigh | VeryHigh | Off |
| NaniteQuality | low | medium | High | High | high | Low |
| MaterialsQuality | low | Low | medium | medium | high | low |
| PostProcessQuality | Low | High | High | High | VeryHigh | Low |
| MotionBlurQuality | Off | Off | Off | Off | Off | Off |
| TexturesStreamingSpeed | Medium | Medium | High | High | VeryHigh | Medium |
| AnisotropicFiltering | x1 | x4 | x8 | x16 | x16 | Off |
| HLODLoadingRange | Near | Medium | Medium | Far | Far | Near |
| SceneCaptureUpscaling | FullResolution | FullResolution | FullResolution | FullResolution | FullResolution | FullResolution |
| DepthOfField | Disabled | Disabled | Enabled | Enabled | Enabled |  |
| Textures |  |  |  |  |  | Low |
| PlatformMisc |  |  |  |  |  | SteamDeckCommon |

## Handheld extras (`PlatformMisc.SteamDeckCommon`)

| Variable | Value |
|---|---|
| `Gbx.AppRelaunchMode` | 0 |
| `Gbx.Wind.Simulate` | 0 |
| `Gbx.Wind.Active` | 0 |
| `gbx.Critters.Enabled` | 0 |
| `r.DepthOfFieldQuality` | 0 |
| `r.Nanite.MaterialVisibility` | 1 |
| `r.TSR.History.ScreenPercentage` | 100 |
| `r.SSS.HalfRes` | 1 |
| `r.SSS.Quality` | 0 |
| `r.SkeletalMeshLODBias` | 1 |
| `r.EdgeDetection2.NormalRejection` | 1 |
| `TaskGraph.OversubscriptionRatio` | 1 |
| `gbx.Input.PoolAllGamepadsToFirstPlayer` | 1 |
| `r.SkyLight.RealTimeReflectionCapture` | 1 |
| `r.LumenScene.SurfaceCache.AtlasSize` | 1024 |
| `r.LumenScene.SurfaceCache.CardTexelDensityScale` | 50 |
| `r.LumenScene.SurfaceCache.CardMaxTexelDensity` | 0.1 |
| `r.LumenScene.SurfaceCache.CardMaxResolution` | 256 |
| `r.LumenScene.SurfaceCache.CardCaptureFactor` | 32 |
| `r.LumenScene.GlobalSDF.SimpleCoverageBasedExpand` | 0 |
| `r.Lumen.ScreenProbeGather.ShortRangeAO` | 0 |
| `r.Lumen.ScreenProbeGather.RadianceCache.ProbeResolution` | 8 |
| `r.Lumen.ScreenProbeGather.DownsampleFactor` | 64 |

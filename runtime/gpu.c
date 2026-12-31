/* `ai.gpu`: compute on the graphics card through Vulkan, opened when the program runs
   (`libvulkan.so.1`, `vulkan-1.dll`, `libvulkan.1.dylib`), so a program builds without the
   Vulkan SDK and runs, on the processor, where there is no Vulkan. Only the parts of the API
   compute needs are declared here, as the Vulkan headers lay them out. */
#ifdef _WIN32
#include <windows.h>
#else
#include <dlfcn.h>
#endif

typedef struct VkInstance_T* VkInstance;
typedef struct VkPhysicalDevice_T* VkPhysicalDevice;
typedef struct VkDevice_T* VkDevice;
typedef struct VkQueue_T* VkQueue;
typedef struct VkCommandBuffer_T* VkCommandBuffer;
typedef uint64_t VkBuffer, VkDeviceMemory, VkShaderModule, VkPipeline, VkPipelineLayout,
    VkDescriptorSetLayout, VkDescriptorPool, VkDescriptorSet, VkCommandPool, VkFence;
typedef int32_t VkResult;
typedef void (*PFN_vkVoidFunction)(void);

typedef struct { uint32_t sType; const void* pNext; const char* pApplicationName; uint32_t applicationVersion;
    const char* pEngineName; uint32_t engineVersion; uint32_t apiVersion; } VkApplicationInfo;
typedef struct { uint32_t sType; const void* pNext; uint32_t flags; const VkApplicationInfo* pApplicationInfo;
    uint32_t enabledLayerCount; const char* const* ppEnabledLayerNames; uint32_t enabledExtensionCount;
    const char* const* ppEnabledExtensionNames; } VkInstanceCreateInfo;
typedef struct { uint32_t queueFlags; uint32_t queueCount; uint32_t timestampValidBits; uint32_t granularity[3]; } VkQueueFamilyProperties;
typedef struct { uint32_t sType; const void* pNext; uint32_t flags; uint32_t queueFamilyIndex; uint32_t queueCount;
    const float* pQueuePriorities; } VkDeviceQueueCreateInfo;
typedef struct { uint32_t sType; const void* pNext; uint32_t flags; uint32_t queueCreateInfoCount;
    const VkDeviceQueueCreateInfo* pQueueCreateInfos; uint32_t enabledLayerCount; const char* const* ppEnabledLayerNames;
    uint32_t enabledExtensionCount; const char* const* ppEnabledExtensionNames; const void* pEnabledFeatures; } VkDeviceCreateInfo;
typedef struct { uint32_t propertyFlags; uint32_t heapIndex; } VkMemoryType;
typedef struct { uint64_t size; uint32_t flags; } VkMemoryHeap;
typedef struct { uint32_t memoryTypeCount; VkMemoryType memoryTypes[32]; uint32_t memoryHeapCount; VkMemoryHeap memoryHeaps[16]; } VkPhysicalDeviceMemoryProperties;
typedef struct { uint32_t sType; const void* pNext; uint32_t flags; uint64_t size; uint32_t usage; uint32_t sharingMode;
    uint32_t queueFamilyIndexCount; const uint32_t* pQueueFamilyIndices; } VkBufferCreateInfo;
typedef struct { uint64_t size; uint64_t alignment; uint32_t memoryTypeBits; } VkMemoryRequirements;
typedef struct { uint32_t sType; const void* pNext; uint64_t allocationSize; uint32_t memoryTypeIndex; } VkMemoryAllocateInfo;
typedef struct { uint32_t sType; const void* pNext; uint32_t flags; size_t codeSize; const uint32_t* pCode; } VkShaderModuleCreateInfo;
typedef struct { uint32_t binding; uint32_t descriptorType; uint32_t descriptorCount; uint32_t stageFlags; const void* pImmutableSamplers; } VkDescriptorSetLayoutBinding;
typedef struct { uint32_t sType; const void* pNext; uint32_t flags; uint32_t bindingCount; const VkDescriptorSetLayoutBinding* pBindings; } VkDescriptorSetLayoutCreateInfo;
typedef struct { uint32_t stageFlags; uint32_t offset; uint32_t size; } VkPushConstantRange;
typedef struct { uint32_t sType; const void* pNext; uint32_t flags; uint32_t setLayoutCount; const VkDescriptorSetLayout* pSetLayouts;
    uint32_t pushConstantRangeCount; const VkPushConstantRange* pPushConstantRanges; } VkPipelineLayoutCreateInfo;
typedef struct { uint32_t sType; const void* pNext; uint32_t flags; uint32_t stage; VkShaderModule module; const char* pName;
    const void* pSpecializationInfo; } VkPipelineShaderStageCreateInfo;
typedef struct { uint32_t sType; const void* pNext; uint32_t flags; VkPipelineShaderStageCreateInfo stage; VkPipelineLayout layout;
    VkPipeline basePipelineHandle; int32_t basePipelineIndex; } VkComputePipelineCreateInfo;
typedef struct { uint32_t type; uint32_t descriptorCount; } VkDescriptorPoolSize;
typedef struct { uint32_t sType; const void* pNext; uint32_t flags; uint32_t maxSets; uint32_t poolSizeCount; const VkDescriptorPoolSize* pPoolSizes; } VkDescriptorPoolCreateInfo;
typedef struct { uint32_t sType; const void* pNext; VkDescriptorPool descriptorPool; uint32_t descriptorSetCount; const VkDescriptorSetLayout* pSetLayouts; } VkDescriptorSetAllocateInfo;
typedef struct { VkBuffer buffer; uint64_t offset; uint64_t range; } VkDescriptorBufferInfo;
typedef struct { uint32_t sType; const void* pNext; VkDescriptorSet dstSet; uint32_t dstBinding; uint32_t dstArrayElement;
    uint32_t descriptorCount; uint32_t descriptorType; const void* pImageInfo; const VkDescriptorBufferInfo* pBufferInfo;
    const void* pTexelBufferView; } VkWriteDescriptorSet;
typedef struct { uint32_t sType; const void* pNext; uint32_t flags; uint32_t queueFamilyIndex; } VkCommandPoolCreateInfo;
typedef struct { uint32_t sType; const void* pNext; VkCommandPool commandPool; uint32_t level; uint32_t commandBufferCount; } VkCommandBufferAllocateInfo;
typedef struct { uint32_t sType; const void* pNext; uint32_t flags; const void* pInheritanceInfo; } VkCommandBufferBeginInfo;
typedef struct { uint32_t sType; const void* pNext; uint32_t srcAccessMask; uint32_t dstAccessMask; } VkMemoryBarrier;
typedef struct { uint64_t srcOffset; uint64_t dstOffset; uint64_t size; } VkBufferCopy;
typedef struct { uint32_t sType; const void* pNext; uint32_t waitSemaphoreCount; const void* pWaitSemaphores; const uint32_t* pWaitDstStageMask;
    uint32_t commandBufferCount; const VkCommandBuffer* pCommandBuffers; uint32_t signalSemaphoreCount; const void* pSignalSemaphores; } VkSubmitInfo;
typedef struct { uint32_t sType; const void* pNext; uint32_t flags; } VkFenceCreateInfo;

/* Each function of Vulkan used here: its name, result and parameters. */
#define HSY_VK_FUNCTIONS(X) \
    X(vkCreateInstance, VkResult, (const VkInstanceCreateInfo*, const void*, VkInstance*)) \
    X(vkDestroyInstance, void, (VkInstance, const void*)) \
    X(vkEnumeratePhysicalDevices, VkResult, (VkInstance, uint32_t*, VkPhysicalDevice*)) \
    X(vkGetPhysicalDeviceProperties, void, (VkPhysicalDevice, void*)) \
    X(vkGetPhysicalDeviceQueueFamilyProperties, void, (VkPhysicalDevice, uint32_t*, VkQueueFamilyProperties*)) \
    X(vkGetPhysicalDeviceMemoryProperties, void, (VkPhysicalDevice, VkPhysicalDeviceMemoryProperties*)) \
    X(vkCreateDevice, VkResult, (VkPhysicalDevice, const VkDeviceCreateInfo*, const void*, VkDevice*)) \
    X(vkDestroyDevice, void, (VkDevice, const void*)) \
    X(vkGetDeviceQueue, void, (VkDevice, uint32_t, uint32_t, VkQueue*)) \
    X(vkCreateBuffer, VkResult, (VkDevice, const VkBufferCreateInfo*, const void*, VkBuffer*)) \
    X(vkDestroyBuffer, void, (VkDevice, VkBuffer, const void*)) \
    X(vkGetBufferMemoryRequirements, void, (VkDevice, VkBuffer, VkMemoryRequirements*)) \
    X(vkAllocateMemory, VkResult, (VkDevice, const VkMemoryAllocateInfo*, const void*, VkDeviceMemory*)) \
    X(vkFreeMemory, void, (VkDevice, VkDeviceMemory, const void*)) \
    X(vkBindBufferMemory, VkResult, (VkDevice, VkBuffer, VkDeviceMemory, uint64_t)) \
    X(vkMapMemory, VkResult, (VkDevice, VkDeviceMemory, uint64_t, uint64_t, uint32_t, void**)) \
    X(vkCreateShaderModule, VkResult, (VkDevice, const VkShaderModuleCreateInfo*, const void*, VkShaderModule*)) \
    X(vkDestroyShaderModule, void, (VkDevice, VkShaderModule, const void*)) \
    X(vkCreateDescriptorSetLayout, VkResult, (VkDevice, const VkDescriptorSetLayoutCreateInfo*, const void*, VkDescriptorSetLayout*)) \
    X(vkDestroyDescriptorSetLayout, void, (VkDevice, VkDescriptorSetLayout, const void*)) \
    X(vkCreatePipelineLayout, VkResult, (VkDevice, const VkPipelineLayoutCreateInfo*, const void*, VkPipelineLayout*)) \
    X(vkDestroyPipelineLayout, void, (VkDevice, VkPipelineLayout, const void*)) \
    X(vkCreateComputePipelines, VkResult, (VkDevice, uint64_t, uint32_t, const VkComputePipelineCreateInfo*, const void*, VkPipeline*)) \
    X(vkDestroyPipeline, void, (VkDevice, VkPipeline, const void*)) \
    X(vkCreateDescriptorPool, VkResult, (VkDevice, const VkDescriptorPoolCreateInfo*, const void*, VkDescriptorPool*)) \
    X(vkDestroyDescriptorPool, void, (VkDevice, VkDescriptorPool, const void*)) \
    X(vkResetDescriptorPool, VkResult, (VkDevice, VkDescriptorPool, uint32_t)) \
    X(vkAllocateDescriptorSets, VkResult, (VkDevice, const VkDescriptorSetAllocateInfo*, VkDescriptorSet*)) \
    X(vkUpdateDescriptorSets, void, (VkDevice, uint32_t, const VkWriteDescriptorSet*, uint32_t, const void*)) \
    X(vkCreateCommandPool, VkResult, (VkDevice, const VkCommandPoolCreateInfo*, const void*, VkCommandPool*)) \
    X(vkDestroyCommandPool, void, (VkDevice, VkCommandPool, const void*)) \
    X(vkAllocateCommandBuffers, VkResult, (VkDevice, const VkCommandBufferAllocateInfo*, VkCommandBuffer*)) \
    X(vkBeginCommandBuffer, VkResult, (VkCommandBuffer, const VkCommandBufferBeginInfo*)) \
    X(vkEndCommandBuffer, VkResult, (VkCommandBuffer)) \
    X(vkResetCommandBuffer, VkResult, (VkCommandBuffer, uint32_t)) \
    X(vkCmdBindPipeline, void, (VkCommandBuffer, uint32_t, VkPipeline)) \
    X(vkCmdBindDescriptorSets, void, (VkCommandBuffer, uint32_t, VkPipelineLayout, uint32_t, uint32_t, const VkDescriptorSet*, uint32_t, const uint32_t*)) \
    X(vkCmdPushConstants, void, (VkCommandBuffer, VkPipelineLayout, uint32_t, uint32_t, uint32_t, const void*)) \
    X(vkCmdDispatch, void, (VkCommandBuffer, uint32_t, uint32_t, uint32_t)) \
    X(vkCmdPipelineBarrier, void, (VkCommandBuffer, uint32_t, uint32_t, uint32_t, uint32_t, const VkMemoryBarrier*, uint32_t, const void*, uint32_t, const void*)) \
    X(vkCmdCopyBuffer, void, (VkCommandBuffer, VkBuffer, VkBuffer, uint32_t, const VkBufferCopy*)) \
    X(vkQueueSubmit, VkResult, (VkQueue, uint32_t, const VkSubmitInfo*, VkFence)) \
    X(vkCreateFence, VkResult, (VkDevice, const VkFenceCreateInfo*, const void*, VkFence*)) \
    X(vkDestroyFence, void, (VkDevice, VkFence, const void*)) \
    X(vkWaitForFences, VkResult, (VkDevice, uint32_t, const VkFence*, uint32_t, uint64_t)) \
    X(vkResetFences, VkResult, (VkDevice, uint32_t, const VkFence*)) \
    X(vkDeviceWaitIdle, VkResult, (VkDevice))

typedef struct {
    VkBuffer buffer;
    VkDeviceMemory memory;
    uint64_t size;
    uint8_t* mapped; /* NULL when the device cannot be written from the processor */
} hsy_gpu_buffer_t;

typedef struct {
    VkShaderModule module;
    VkDescriptorSetLayout set_layout;
    VkPipelineLayout layout;
    VkPipeline pipeline;
    uint32_t bindings;
} hsy_gpu_pipeline_t;

typedef struct {
#define HSY_VK_FIELD(name, result, params) result (*name) params;
    HSY_VK_FUNCTIONS(HSY_VK_FIELD)
#undef HSY_VK_FIELD
    void* library;
    VkInstance instance;
    VkPhysicalDevice physical;
    VkDevice device;
    VkQueue queue;
    uint32_t family;
    VkPhysicalDeviceMemoryProperties memory;
    char name[256];
    uint32_t type;
    uint64_t max_range;
    VkCommandPool pool;
    VkCommandBuffer commands;
    VkCommandBuffer transfer;
    VkFence fence;
    VkDescriptorPool descriptors;
    hsy_gpu_buffer_t* buffers;
    size_t buffer_count, buffer_cap;
    hsy_gpu_pipeline_t* pipelines;
    size_t pipeline_count, pipeline_cap;
    size_t staging; /* a buffer of `HSY_GPU_STAGING` bytes the processor writes, 0 until needed */
    int recording;
    VkResult begun; /* what beginning the list gave, told by the first dispatch */
} hsy_gpu;

#define HSY_GPU_STAGING ((uint64_t)64 << 20)
#define HSY_GPU_PUSH 64
#define HSY_GPU_SETS 8192

static char hsy_gpu_failure[256];
static void hsy_gpu_fail(const char* what, VkResult r) {
    snprintf(hsy_gpu_failure, sizeof hsy_gpu_failure, "%s failed (Vulkan error %d)", what, (int)r);
}
const uint8_t* hsy_gpu_error(void);
const uint8_t* hsy_gpu_error(void) { return (const uint8_t*)hsy_gpu_failure; }

static void* hsy_gpu_library(void) {
#if defined(_WIN32)
    return (void*)LoadLibraryA("vulkan-1.dll");
#elif defined(__APPLE__)
    /* Homebrew's folder on Apple's chips is not among those macOS looks in. */
    const char* names[] = {"libvulkan.1.dylib", "libMoltenVK.dylib", "/opt/homebrew/lib/libvulkan.1.dylib", "/opt/homebrew/lib/libMoltenVK.dylib"};
    void* lib = NULL;
    for (size_t i = 0; i < 4 && !lib; i++) lib = dlopen(names[i], RTLD_NOW | RTLD_LOCAL);
    return lib;
#else
    void* lib = dlopen("libvulkan.so.1", RTLD_NOW | RTLD_LOCAL);
    if (!lib) lib = dlopen("libvulkan.so", RTLD_NOW | RTLD_LOCAL);
    return lib;
#endif
}
static PFN_vkVoidFunction hsy_gpu_symbol(void* lib, const char* name) {
#ifdef _WIN32
    return (PFN_vkVoidFunction)GetProcAddress((HMODULE)lib, name);
#else
    return (PFN_vkVoidFunction)dlsym(lib, name);
#endif
}

void hsy_gpu_close(uint8_t* handle);

/* The first device that computes, a graphics card before any other; NULL, with
   `hsy_gpu_error` saying why, when there is none. */
uint8_t* hsy_gpu_open(void);
uint8_t* hsy_gpu_open(void) {
    hsy_gpu* g = (hsy_gpu*)calloc(1, sizeof(hsy_gpu));
    if (!g) hsy_panic("out of memory");
    g->library = hsy_gpu_library();
    if (!g->library) {
        snprintf(hsy_gpu_failure, sizeof hsy_gpu_failure, "Vulkan is not installed");
        free(g);
        return NULL;
    }
    PFN_vkVoidFunction (*get)(VkInstance, const char*) =
        (PFN_vkVoidFunction (*)(VkInstance, const char*))hsy_gpu_symbol(g->library, "vkGetInstanceProcAddr");
    if (!get) {
        snprintf(hsy_gpu_failure, sizeof hsy_gpu_failure, "the Vulkan library has no vkGetInstanceProcAddr");
        hsy_gpu_close((uint8_t*)g);
        return NULL;
    }
    g->vkCreateInstance = (VkResult (*)(const VkInstanceCreateInfo*, const void*, VkInstance*))get(NULL, "vkCreateInstance");
    VkApplicationInfo app = {0, NULL, "hesychia", 1, "hesychia", 1, (1u << 22) | (1u << 12)};
    VkInstanceCreateInfo info = {1, NULL, 0, &app, 0, NULL, 0, NULL};
#ifdef __APPLE__
    const char* portability[] = {"VK_KHR_portability_enumeration"};
    info.flags = 1; /* VK_INSTANCE_CREATE_ENUMERATE_PORTABILITY_BIT_KHR */
    info.enabledExtensionCount = 1;
    info.ppEnabledExtensionNames = portability;
#endif
    VkResult r = g->vkCreateInstance ? g->vkCreateInstance(&info, NULL, &g->instance) : -1;
#ifdef __APPLE__
    if (r == -7) { /* MoltenVK without a Vulkan loader may not know the extension, nor need it */
        info.flags = 0;
        info.enabledExtensionCount = 0;
        r = g->vkCreateInstance(&info, NULL, &g->instance);
    }
#endif
    if (r != 0) {
        hsy_gpu_fail("vkCreateInstance", r);
        hsy_gpu_close((uint8_t*)g);
        return NULL;
    }
#define HSY_VK_LOAD(name, result, params) g->name = (result (*) params)get(g->instance, #name);
    HSY_VK_FUNCTIONS(HSY_VK_LOAD)
#undef HSY_VK_LOAD
#define HSY_VK_CHECK(name, result, params) if (!g->name) { snprintf(hsy_gpu_failure, sizeof hsy_gpu_failure, "Vulkan has no %s", #name); hsy_gpu_close((uint8_t*)g); return NULL; }
    HSY_VK_FUNCTIONS(HSY_VK_CHECK)
#undef HSY_VK_CHECK
    uint32_t count = 0;
    g->vkEnumeratePhysicalDevices(g->instance, &count, NULL);
    if (count == 0) {
        snprintf(hsy_gpu_failure, sizeof hsy_gpu_failure, "Vulkan finds no device");
        hsy_gpu_close((uint8_t*)g);
        return NULL;
    }
    VkPhysicalDevice devices[16];
    if (count > 16) count = 16;
    g->vkEnumeratePhysicalDevices(g->instance, &count, devices);
    /* VkPhysicalDeviceProperties: the type at byte 16, the name at 20, the limits at 296, of
       which `maxStorageBufferRange` is the eighth number. */
    int best_rank = -1;
    for (uint32_t i = 0; i < count; i++) {
        uint8_t properties[1024];
        memset(properties, 0, sizeof properties);
        g->vkGetPhysicalDeviceProperties(devices[i], properties);
        uint32_t type;
        memcpy(&type, properties + 16, 4);
        /* discrete, integrated, virtual, then the processor (lavapipe, SwiftShader) */
        int rank = type == 2 ? 4 : type == 1 ? 3 : type == 3 ? 2 : type == 4 ? 1 : 0;
        uint32_t families = 0;
        g->vkGetPhysicalDeviceQueueFamilyProperties(devices[i], &families, NULL);
        VkQueueFamilyProperties family[16];
        if (families > 16) families = 16;
        g->vkGetPhysicalDeviceQueueFamilyProperties(devices[i], &families, family);
        for (uint32_t f = 0; f < families; f++) {
            if ((family[f].queueFlags & 2) && rank > best_rank) { /* VK_QUEUE_COMPUTE_BIT */
                best_rank = rank;
                g->physical = devices[i];
                g->family = f;
                memcpy(g->name, properties + 20, 255);
                g->type = type;
                uint32_t range;
                memcpy(&range, properties + 296 + 7 * 4, 4);
                g->max_range = range;
                break;
            }
        }
    }
    if (best_rank < 0) {
        snprintf(hsy_gpu_failure, sizeof hsy_gpu_failure, "Vulkan finds no device that computes");
        hsy_gpu_close((uint8_t*)g);
        return NULL;
    }
    float priority = 1.0f;
    VkDeviceQueueCreateInfo queue = {2, NULL, 0, g->family, 1, &priority};
    VkDeviceCreateInfo device = {3, NULL, 0, 1, &queue, 0, NULL, 0, NULL, NULL};
#ifdef __APPLE__
    const char* subset[] = {"VK_KHR_portability_subset"};
    device.enabledExtensionCount = 1;
    device.ppEnabledExtensionNames = subset;
#endif
    r = g->vkCreateDevice(g->physical, &device, NULL, &g->device);
    if (r != 0) {
        hsy_gpu_fail("vkCreateDevice", r);
        hsy_gpu_close((uint8_t*)g);
        return NULL;
    }
    g->vkGetDeviceQueue(g->device, g->family, 0, &g->queue);
    g->vkGetPhysicalDeviceMemoryProperties(g->physical, &g->memory);
    VkCommandPoolCreateInfo pool = {39, NULL, 2 /* RESET_COMMAND_BUFFER */, g->family};
    VkCommandBufferAllocateInfo two = {40, NULL, 0, 0, 2};
    VkDescriptorPoolSize sizes = {7 /* STORAGE_BUFFER */, HSY_GPU_SETS * 8};
    VkDescriptorPoolCreateInfo descriptors = {33, NULL, 0, HSY_GPU_SETS, 1, &sizes};
    VkFenceCreateInfo fence = {8, NULL, 0};
    VkCommandBuffer buffers[2];
    if ((r = g->vkCreateCommandPool(g->device, &pool, NULL, &g->pool)) != 0
        || ((two.commandPool = g->pool), (r = g->vkAllocateCommandBuffers(g->device, &two, buffers))) != 0
        || (r = g->vkCreateDescriptorPool(g->device, &descriptors, NULL, &g->descriptors)) != 0
        || (r = g->vkCreateFence(g->device, &fence, NULL, &g->fence)) != 0) {
        hsy_gpu_fail("setting up the device", r);
        hsy_gpu_close((uint8_t*)g);
        return NULL;
    }
    g->commands = buffers[0];
    g->transfer = buffers[1];
    return (uint8_t*)g;
}

const uint8_t* hsy_gpu_name(uint8_t* handle);
const uint8_t* hsy_gpu_name(uint8_t* handle) { return (const uint8_t*)((hsy_gpu*)handle)->name; }
/* Whether the device is the processor itself, as Mesa's lavapipe and SwiftShader are. */
int32_t hsy_gpu_is_processor(uint8_t* handle);
int32_t hsy_gpu_is_processor(uint8_t* handle) { return ((hsy_gpu*)handle)->type == 4; }
uint64_t hsy_gpu_max_buffer(uint8_t* handle);
uint64_t hsy_gpu_max_buffer(uint8_t* handle) { return ((hsy_gpu*)handle)->max_range; }

/* Memory for `need` in the first type that has all of `want` and room left: its type, or -1. */
static int hsy_gpu_memory(hsy_gpu* g, const VkMemoryRequirements* need, uint32_t want, VkDeviceMemory* memory) {
    for (uint32_t i = 0; i < g->memory.memoryTypeCount; i++) {
        if (!(need->memoryTypeBits & (1u << i)) || (g->memory.memoryTypes[i].propertyFlags & want) != want) continue;
        VkMemoryAllocateInfo allocate = {5, NULL, need->size, i};
        if (g->vkAllocateMemory(g->device, &allocate, NULL, memory) == 0) return (int)i;
    }
    return -1;
}

/* A storage buffer of `bytes`, as a number from 1; 0, with `hsy_gpu_error` set, when the device
   cannot make it. Memory the processor can write is taken when the device has it (one memory, or
   a card that shows its memory), so writes go straight to it; otherwise they go through a
   staging buffer. Many cards show a window of 256 MB only: once it is full, the rest of the
   card's memory is taken. `host` asks for memory the processor writes, wherever it is. */
size_t hsy_gpu_buffer(uint8_t* handle, uint64_t bytes, int32_t host);
size_t hsy_gpu_buffer(uint8_t* handle, uint64_t bytes, int32_t host) {
    hsy_gpu* g = (hsy_gpu*)handle;
    if (bytes == 0) bytes = 4;
    if (bytes > g->max_range) {
        snprintf(hsy_gpu_failure, sizeof hsy_gpu_failure, "a buffer of %llu bytes is larger than the device takes (%llu)",
                 (unsigned long long)bytes, (unsigned long long)g->max_range);
        return 0;
    }
    hsy_gpu_buffer_t b = {0, 0, bytes, NULL};
    /* STORAGE_BUFFER | TRANSFER_SRC | TRANSFER_DST */
    VkBufferCreateInfo info = {12, NULL, 0, bytes, 0x20 | 0x1 | 0x2, 0, 0, NULL};
    VkResult r = g->vkCreateBuffer(g->device, &info, NULL, &b.buffer);
    if (r != 0) { hsy_gpu_fail("vkCreateBuffer", r); return 0; }
    VkMemoryRequirements need;
    g->vkGetBufferMemoryRequirements(g->device, b.buffer, &need);
    /* DEVICE_LOCAL 1, HOST_VISIBLE 2, HOST_COHERENT 4 */
    int type = hsy_gpu_memory(g, &need, 1 | 2 | 4, &b.memory);
    if (type < 0 && host) type = hsy_gpu_memory(g, &need, 2 | 4, &b.memory);
    if (type < 0) type = hsy_gpu_memory(g, &need, 1, &b.memory);
    if (type < 0) type = hsy_gpu_memory(g, &need, 0, &b.memory);
    if (type < 0) {
        g->vkDestroyBuffer(g->device, b.buffer, NULL);
        snprintf(hsy_gpu_failure, sizeof hsy_gpu_failure, "the device has no memory left for %llu bytes", (unsigned long long)bytes);
        return 0;
    }
    if ((r = g->vkBindBufferMemory(g->device, b.buffer, b.memory, (uint64_t)0)) != 0) {
        g->vkDestroyBuffer(g->device, b.buffer, NULL);
        g->vkFreeMemory(g->device, b.memory, NULL);
        hsy_gpu_fail("vkBindBufferMemory", r);
        return 0;
    }
    if ((g->memory.memoryTypes[type].propertyFlags & (2 | 4)) == (2 | 4)) {
        void* at = NULL;
        if (g->vkMapMemory(g->device, b.memory, (uint64_t)0, (uint64_t)~0ull, 0, &at) == 0) b.mapped = (uint8_t*)at;
    }
    if (g->buffer_count == g->buffer_cap) {
        size_t cap = g->buffer_cap ? g->buffer_cap * 2 : 64;
        hsy_gpu_buffer_t* grown = (hsy_gpu_buffer_t*)realloc(g->buffers, cap * sizeof *grown);
        if (!grown) hsy_panic("out of memory");
        g->buffers = grown;
        g->buffer_cap = cap;
    }
    g->buffers[g->buffer_count++] = b;
    return g->buffer_count;
}

static int hsy_gpu_submit(hsy_gpu* g, VkCommandBuffer commands) {
    VkSubmitInfo submit = {4, NULL, 0, NULL, NULL, 1, &commands, 0, NULL};
    VkResult r = g->vkQueueSubmit(g->queue, 1, &submit, g->fence);
    if (r == 0) r = g->vkWaitForFences(g->device, 1, &g->fence, 1, (uint64_t)~0ull);
    g->vkResetFences(g->device, 1, &g->fence);
    if (r != 0) { hsy_gpu_fail("running commands", r); return -1; }
    return 0;
}

/* Copies between a buffer and the staging buffer, one way or the other, and waits. */
static int hsy_gpu_copy(hsy_gpu* g, size_t from, uint64_t from_at, size_t to, uint64_t to_at, uint64_t bytes) {
    VkCommandBufferBeginInfo begin = {42, NULL, 1 /* ONE_TIME_SUBMIT */, NULL};
    g->vkResetCommandBuffer(g->transfer, 0);
    VkResult r = g->vkBeginCommandBuffer(g->transfer, &begin);
    if (r != 0) { hsy_gpu_fail("vkBeginCommandBuffer", r); return -1; }
    VkBufferCopy region = {from_at, to_at, bytes};
    g->vkCmdCopyBuffer(g->transfer, g->buffers[from - 1].buffer, g->buffers[to - 1].buffer, 1, &region);
    VkMemoryBarrier barrier = {46, NULL, 0x1000 /* TRANSFER_WRITE */, 0x20 | 0x40 | 0x2000 /* SHADER_READ, SHADER_WRITE, HOST_READ */};
    g->vkCmdPipelineBarrier(g->transfer, 0x1000 /* TRANSFER */, 0x800 | 0x4000 /* COMPUTE, HOST */, 0, 1, &barrier, 0, NULL, 0, NULL);
    r = g->vkEndCommandBuffer(g->transfer);
    if (r != 0) { hsy_gpu_fail("vkEndCommandBuffer", r); return -1; }
    return hsy_gpu_submit(g, g->transfer);
}

static int hsy_gpu_staging(hsy_gpu* g) {
    if (!g->staging) g->staging = hsy_gpu_buffer((uint8_t*)g, HSY_GPU_STAGING, 1);
    if (!g->staging) return -1;
    if (g->buffers[g->staging - 1].mapped) return 0;
    snprintf(hsy_gpu_failure, sizeof hsy_gpu_failure, "the device shows no memory to the processor");
    return -1;
}

/* Writes `bytes` from `src` into buffer `id` at `offset`; -1 on failure. */
int32_t hsy_gpu_write(uint8_t* handle, size_t id, uint64_t offset, const uint8_t* src, uint64_t bytes);
int32_t hsy_gpu_write(uint8_t* handle, size_t id, uint64_t offset, const uint8_t* src, uint64_t bytes) {
    hsy_gpu* g = (hsy_gpu*)handle;
    hsy_gpu_buffer_t* b = &g->buffers[id - 1];
    if (offset > b->size || bytes > b->size - offset) hsy_panic("gpu: a write past the end of a buffer");
    if (b->mapped) {
        memcpy(b->mapped + offset, src, bytes);
        return 0;
    }
    if (hsy_gpu_staging(g) != 0) return -1;
    while (bytes > 0) {
        uint64_t part = bytes < HSY_GPU_STAGING ? bytes : HSY_GPU_STAGING;
        memcpy(g->buffers[g->staging - 1].mapped, src, part);
        if (hsy_gpu_copy(g, g->staging, 0, id, offset, part) != 0) return -1;
        src += part;
        offset += part;
        bytes -= part;
    }
    return 0;
}

/* Reads `bytes` of buffer `id` from `offset` into `dst`; -1 on failure. */
int32_t hsy_gpu_read(uint8_t* handle, size_t id, uint64_t offset, uint8_t* dst, uint64_t bytes);
int32_t hsy_gpu_read(uint8_t* handle, size_t id, uint64_t offset, uint8_t* dst, uint64_t bytes) {
    hsy_gpu* g = (hsy_gpu*)handle;
    hsy_gpu_buffer_t* b = &g->buffers[id - 1];
    if (offset > b->size || bytes > b->size - offset) hsy_panic("gpu: a read past the end of a buffer");
    if (b->mapped) {
        memcpy(dst, b->mapped + offset, bytes);
        return 0;
    }
    if (hsy_gpu_staging(g) != 0) return -1;
    while (bytes > 0) {
        uint64_t part = bytes < HSY_GPU_STAGING ? bytes : HSY_GPU_STAGING;
        if (hsy_gpu_copy(g, id, offset, g->staging, 0, part) != 0) return -1;
        memcpy(dst, g->buffers[g->staging - 1].mapped, part);
        dst += part;
        offset += part;
        bytes -= part;
    }
    return 0;
}

/* A compute pipeline from SPIR-V, whose shader reads `bindings` storage buffers (bindings 0 on)
   and up to 64 bytes of push constants; a number from 1, or 0 on failure. */
size_t hsy_gpu_pipeline(uint8_t* handle, const uint32_t* code, size_t words, uint32_t bindings);
size_t hsy_gpu_pipeline(uint8_t* handle, const uint32_t* code, size_t words, uint32_t bindings) {
    hsy_gpu* g = (hsy_gpu*)handle;
    hsy_gpu_pipeline_t p = {0, 0, 0, 0, bindings};
    VkShaderModuleCreateInfo module = {16, NULL, 0, words * 4, code};
    VkDescriptorSetLayoutBinding binding[8];
    if (bindings > 8) hsy_panic("gpu: more than 8 buffers for one shader");
    for (uint32_t i = 0; i < bindings; i++) {
        binding[i] = (VkDescriptorSetLayoutBinding){i, 7 /* STORAGE_BUFFER */, 1, 0x20 /* COMPUTE */, NULL};
    }
    VkDescriptorSetLayoutCreateInfo set = {32, NULL, 0, bindings, binding};
    VkPushConstantRange push = {0x20, 0, HSY_GPU_PUSH};
    VkResult r = g->vkCreateShaderModule(g->device, &module, NULL, &p.module);
    if (r == 0) r = g->vkCreateDescriptorSetLayout(g->device, &set, NULL, &p.set_layout);
    VkPipelineLayoutCreateInfo layout = {30, NULL, 0, 1, &p.set_layout, 1, &push};
    if (r == 0) r = g->vkCreatePipelineLayout(g->device, &layout, NULL, &p.layout);
    VkComputePipelineCreateInfo pipeline = {29, NULL, 0, {18, NULL, 0, 0x20, p.module, "main", NULL}, p.layout, 0, -1};
    if (r == 0) r = g->vkCreateComputePipelines(g->device, (uint64_t)0, 1, &pipeline, NULL, &p.pipeline);
    if (r != 0) {
        hsy_gpu_fail("making a compute pipeline", r);
        if (p.layout) g->vkDestroyPipelineLayout(g->device, p.layout, NULL);
        if (p.set_layout) g->vkDestroyDescriptorSetLayout(g->device, p.set_layout, NULL);
        if (p.module) g->vkDestroyShaderModule(g->device, p.module, NULL);
        return 0;
    }
    if (g->pipeline_count == g->pipeline_cap) {
        size_t cap = g->pipeline_cap ? g->pipeline_cap * 2 : 32;
        hsy_gpu_pipeline_t* grown = (hsy_gpu_pipeline_t*)realloc(g->pipelines, cap * sizeof *grown);
        if (!grown) hsy_panic("out of memory");
        g->pipelines = grown;
        g->pipeline_cap = cap;
    }
    g->pipelines[g->pipeline_count++] = p;
    return g->pipeline_count;
}

/* Starts a list of dispatches, run together by `hsy_gpu_run`. */
void hsy_gpu_begin(uint8_t* handle);
void hsy_gpu_begin(uint8_t* handle) {
    hsy_gpu* g = (hsy_gpu*)handle;
    g->vkResetDescriptorPool(g->device, g->descriptors, 0);
    g->vkResetCommandBuffer(g->commands, 0);
    VkCommandBufferBeginInfo begin = {42, NULL, 1, NULL};
    g->begun = g->vkBeginCommandBuffer(g->commands, &begin);
    g->recording = 1;
}

/* Adds a dispatch of `pipeline` over `x` by `y` workgroups, on `count` buffers, with 64 bytes
   of push constants; each dispatch sees what the ones before it wrote. -1 on failure. */
int32_t hsy_gpu_dispatch(uint8_t* handle, size_t pipeline, const size_t* buffers, uint32_t count, const uint32_t* push, uint32_t x, uint32_t y);
int32_t hsy_gpu_dispatch(uint8_t* handle, size_t pipeline, const size_t* buffers, uint32_t count, const uint32_t* push, uint32_t x, uint32_t y) {
    hsy_gpu* g = (hsy_gpu*)handle;
    hsy_gpu_pipeline_t* p = &g->pipelines[pipeline - 1];
    if (!g->recording || count != p->bindings) hsy_panic("gpu: a dispatch outside begin/run, or with the wrong buffers");
    if (g->begun != 0) { hsy_gpu_fail("vkBeginCommandBuffer", g->begun); return -1; }
    VkDescriptorSet set;
    VkDescriptorSetAllocateInfo allocate = {34, NULL, g->descriptors, 1, &p->set_layout};
    VkResult r = g->vkAllocateDescriptorSets(g->device, &allocate, &set);
    if (r != 0) { hsy_gpu_fail("vkAllocateDescriptorSets", r); return -1; }
    VkDescriptorBufferInfo info[8];
    VkWriteDescriptorSet write[8];
    for (uint32_t i = 0; i < count; i++) {
        info[i] = (VkDescriptorBufferInfo){g->buffers[buffers[i] - 1].buffer, 0, (uint64_t)~0ull};
        write[i] = (VkWriteDescriptorSet){35, NULL, set, i, 0, 1, 7, NULL, &info[i], NULL};
    }
    g->vkUpdateDescriptorSets(g->device, count, write, 0, NULL);
    g->vkCmdBindPipeline(g->commands, 1 /* COMPUTE */, p->pipeline);
    g->vkCmdBindDescriptorSets(g->commands, 1, p->layout, 0, 1, &set, 0, NULL);
    g->vkCmdPushConstants(g->commands, p->layout, 0x20, 0, HSY_GPU_PUSH, push);
    g->vkCmdDispatch(g->commands, x, y, 1);
    VkMemoryBarrier barrier = {46, NULL, 0x40 /* SHADER_WRITE */, 0x20 | 0x40};
    g->vkCmdPipelineBarrier(g->commands, 0x800, 0x800, 0, 1, &barrier, 0, NULL, 0, NULL);
    return 0;
}

/* Runs the dispatches since `hsy_gpu_begin` and waits for them; -1 on failure. */
int32_t hsy_gpu_run(uint8_t* handle);
int32_t hsy_gpu_run(uint8_t* handle) {
    hsy_gpu* g = (hsy_gpu*)handle;
    VkMemoryBarrier barrier = {46, NULL, 0x40, 0x2000 /* HOST_READ */};
    g->vkCmdPipelineBarrier(g->commands, 0x800, 0x4000, 0, 1, &barrier, 0, NULL, 0, NULL);
    VkResult r = g->vkEndCommandBuffer(g->commands);
    g->recording = 0;
    if (r != 0) { hsy_gpu_fail("vkEndCommandBuffer", r); return -1; }
    return hsy_gpu_submit(g, g->commands);
}

void hsy_gpu_close(uint8_t* handle) {
    hsy_gpu* g = (hsy_gpu*)handle;
    if (g->device) {
        g->vkDeviceWaitIdle(g->device);
        for (size_t i = 0; i < g->pipeline_count; i++) {
            g->vkDestroyPipeline(g->device, g->pipelines[i].pipeline, NULL);
            g->vkDestroyPipelineLayout(g->device, g->pipelines[i].layout, NULL);
            g->vkDestroyDescriptorSetLayout(g->device, g->pipelines[i].set_layout, NULL);
            g->vkDestroyShaderModule(g->device, g->pipelines[i].module, NULL);
        }
        for (size_t i = 0; i < g->buffer_count; i++) {
            if (!g->buffers[i].buffer) continue;
            g->vkDestroyBuffer(g->device, g->buffers[i].buffer, NULL);
            g->vkFreeMemory(g->device, g->buffers[i].memory, NULL);
        }
        if (g->fence) g->vkDestroyFence(g->device, g->fence, NULL);
        if (g->descriptors) g->vkDestroyDescriptorPool(g->device, g->descriptors, NULL);
        if (g->pool) g->vkDestroyCommandPool(g->device, g->pool, NULL);
        g->vkDestroyDevice(g->device, NULL);
    }
    if (g->instance && g->vkDestroyInstance) g->vkDestroyInstance(g->instance, NULL);
#ifdef _WIN32
    if (g->library) FreeLibrary((HMODULE)g->library);
#else
    if (g->library) dlclose(g->library);
#endif
    free(g->buffers);
    free(g->pipelines);
    free(g);
}


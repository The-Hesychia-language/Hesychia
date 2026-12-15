// Shared by every shader of ai.gpu: 64 threads to a workgroup, 16 numbers of push constants.
#version 450
layout(local_size_x = 64) in;
layout(push_constant) uniform Push { uint p[16]; };

shared float partial[64];

// The sum of `value` over the 64 threads of the workgroup, given to all of them.
float workgroup_sum(float value) {
    uint t = gl_LocalInvocationID.x;
    partial[t] = value;
    barrier();
    for (uint step = 32; step > 0; step >>= 1) {
        if (t < step) partial[t] += partial[t + step];
        barrier();
    }
    float total = partial[0];
    barrier();
    return total;
}

float workgroup_max(float value) {
    uint t = gl_LocalInvocationID.x;
    partial[t] = value;
    barrier();
    for (uint step = 32; step > 0; step >>= 1) {
        if (t < step) partial[t] = max(partial[t], partial[t + step]);
        barrier();
    }
    float top = partial[0];
    barrier();
    return top;
}

// The workgroup's number, over a grid of up to 65535 by 65535.
uint group_index() {
    return gl_WorkGroupID.y * gl_NumWorkGroups.x + gl_WorkGroupID.x;
}

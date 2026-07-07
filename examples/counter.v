module Counter (
    input wire clk,
    input wire rst,
    input wire enable,
    output wire [7:0] count
);

    reg [7:0] counter = 8'd0;

    always @(posedge clk) begin
        if (rst) begin
            counter <= 8'd0;
        end else if (enable) begin
            counter <= (counter + 8'd1);
        end
    end

    assign count = counter;

endmodule

